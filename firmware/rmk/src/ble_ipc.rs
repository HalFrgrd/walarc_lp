//! nRF5340 Dual-Core BLE HCI IPC Transport (`zephyr,bt-hci-ipc` over OpenAMP static vrings).
//!
//! Communicates with the Network Core (`cpunet`) running Zephyr's `hci_ipc` sample via the
//! 64 KB shared SRAM region (`0x2007_0000..0x2008_0000`) and the hardware `IPC` peripheral
//! (Channel 0 = Host->Remote TX, Channel 1 = Remote->Host RX).

use core::cell::RefCell;
use core::ptr::{read_volatile, write_volatile};
use core::sync::atomic::{Ordering, fence};

use bt_hci::ReadHciError;
use bt_hci::controller::ExternalController;
use bt_hci::transport::{PacketKind, PacketToController, PacketToHost, Transport, WithIndicator};
use embassy_nrf::Peri;
use embassy_nrf::ipc::{Event, InterruptHandler, Ipc, IpcChannel};
use embassy_nrf::peripherals::IPC;
use embassy_sync::blocking_mutex::raw::NoopRawMutex;
use embassy_sync::mutex::Mutex;
use embassy_sync::signal::Signal;
use embedded_io::ErrorType;
use rand_chacha::ChaCha12Rng;
use rand_core::SeedableRng;

/// Number of HCI command/data slots in `ExternalController`.
pub const HCI_SLOTS: usize = 16;

/// Concrete BLE HCI controller type for nRF5340 IPC.
#[allow(dead_code)]
pub type Nrf5340BleController<'d> = ExternalController<Nrf5340HciTransport<'d>, HCI_SLOTS>;

// Shared SRAM layout matching Zephyr `zephyr,ipc-openamp-static-vrings` on `sram0_shared`
const SHM_BASE: usize = 0x2007_0000;
const SHM_SIZE: usize = 0x0001_0000; // 64 KB
const VDEV_STATUS_ADDR: usize = SHM_BASE;
const VIRTIO_CONFIG_STATUS_DRIVER_OK: u8 = 0x04;

const NUM_DESC: usize = 32;
const BUF_SIZE: usize = 512;
const SHM_POOL_BASE: usize = SHM_BASE + 4; // 0x2007_0004
const RVQ_BUF_BASE: usize = SHM_POOL_BASE; // 32 * 512 = 16 KB (0x2007_0004..0x2007_4004)
const SVQ_BUF_BASE: usize = SHM_POOL_BASE + NUM_DESC * BUF_SIZE; // 0x2007_4004..0x2007_8004

// VRING addresses matching `vr_shm_configure` in Zephyr `ipc_rpmsg_static_vrings.c`:
// vr->rx_addr = 0x2007_8004 (SVQ: Host TX -> Remote RX)
// vr->tx_addr = 0x2007_8354 (RVQ: Remote TX -> Host RX)
const SVQ_VRING_ADDR: usize = SHM_POOL_BASE + 2 * NUM_DESC * BUF_SIZE; // 0x2007_8004
const VRING_STRIDE: usize = 848; // ROUND_UP(vring_size(32, 4), 4)
const RVQ_VRING_ADDR: usize = SVQ_VRING_ADDR + VRING_STRIDE; // 0x2007_8354

const VRING_DESC_OFFSET: usize = 0;
const VRING_AVAIL_OFFSET: usize = NUM_DESC * 16; // 512
const VRING_USED_OFFSET: usize = (VRING_AVAIL_OFFSET + 4 + NUM_DESC * 2 + 2 + 3) & !3; // 584

const VRING_DESC_F_WRITE: u16 = 2;
const VRING_USED_F_NO_NOTIFY: u16 = 1;
const VQ_RING_DESC_CHAIN_END: u16 = 32768;

// RPMsg constants
const RPMSG_NS_EPT_ADDR: u32 = 53; // 0x35
const LOCAL_EPT_ADDR: u32 = 0x0400; // 1024

#[repr(C)]
#[derive(Clone, Copy)]
struct VringDesc {
    addr: u64,
    len: u32,
    flags: u16,
    next: u16,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct VringUsedElem {
    id: u32,
    len: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct RpmsgHdr {
    src: u32,
    dst: u32,
    reserved: u32,
    len: u16,
    flags: u16,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct RpmsgNsMsg {
    name: [u8; 32],
    addr: u32,
    flags: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, defmt::Format)]
pub enum IpcHciError {
    BufferTooSmall,
    InvalidPacket,
    Io,
}

impl core::fmt::Display for IpcHciError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{:?}", self)
    }
}

impl core::error::Error for IpcHciError {}

impl embedded_io::Error for IpcHciError {
    fn kind(&self) -> embedded_io::ErrorKind {
        match self {
            Self::BufferTooSmall => embedded_io::ErrorKind::OutOfMemory,
            Self::InvalidPacket => embedded_io::ErrorKind::InvalidData,
            Self::Io => embedded_io::ErrorKind::Other,
        }
    }
}

impl<E: embedded_io::Error> From<ReadHciError<E>> for IpcHciError {
    fn from(err: ReadHciError<E>) -> Self {
        match err {
            ReadHciError::BufferTooSmall => Self::BufferTooSmall,
            ReadHciError::InvalidValue => Self::InvalidPacket,
            ReadHciError::Read(_) => Self::Io,
        }
    }
}

struct TxState<'d> {
    tx_event: Event<'d>,
    svq_avail_idx: u16,
    remote_ept_addr: u32,
}

struct RxState<'d> {
    rx_event: Event<'d>,
    rvq_used_cons_idx: u16,
    rvq_avail_idx: u16,
}

/// HCI Transport over nRF5340 IPC + Shared SRAM OpenAMP VirtIO RPMsg rings.
pub struct Nrf5340HciTransport<'d> {
    tx: Mutex<NoopRawMutex, RefCell<TxState<'d>>>,
    rx: Mutex<NoopRawMutex, RefCell<RxState<'d>>>,
    bound_signal: Signal<NoopRawMutex, u32>,
}

impl<'d> Nrf5340HciTransport<'d> {
    /// Initialize shared SRAM VirtIO RPMsg rings, configure IPC channels 0/1, and boot the Network Core.
    pub fn new(
        ipc_peri: Peri<'d, IPC>,
        irqs: impl embassy_nrf::interrupt::typelevel::Binding<
            embassy_nrf::interrupt::typelevel::IPC,
            InterruptHandler<IPC>,
        > + 'd,
    ) -> Self {
        use embassy_nrf::pac;
        use embassy_nrf::pac::reset::vals::Forceoff;

        // 1. Hold Network Core in reset while configuring SPU and shared SRAM
        pac::RESET.network().forceoff().write(|w| w.set_forceoff(Forceoff::Hold));

        // 2. Retain Network Core in Secure bus domain so it can access shared SRAM (0x2007_0000)
        pac::SPU.extdomain(0).perm().write(|w| {
            w.set_secattr(true);
        });

        // 3. Initialize shared SRAM and VirtIO RPMsg rings (SVQ @ 0x2007_8004, RVQ @ 0x2007_8354)
        unsafe {
            core::ptr::write_bytes(SHM_BASE as *mut u8, 0, SHM_SIZE);

            // Initialize SVQ descriptor chain (Host TX -> Remote RX)
            let svq_desc = (SVQ_VRING_ADDR + VRING_DESC_OFFSET) as *mut VringDesc;
            for i in 0..NUM_DESC {
                write_volatile(
                    svq_desc.add(i),
                    VringDesc {
                        addr: (SVQ_BUF_BASE + i * BUF_SIZE) as u64,
                        len: BUF_SIZE as u32,
                        flags: 0,
                        next: if i + 1 < NUM_DESC {
                            (i + 1) as u16
                        } else {
                            VQ_RING_DESC_CHAIN_END
                        },
                    },
                );
            }
            // Suppress TX-complete notifications on SVQ (`virtqueue_disable_cb(rvdev->svq)`)
            let svq_used_flags = (SVQ_VRING_ADDR + VRING_USED_OFFSET) as *mut u16;
            write_volatile(svq_used_flags, VRING_USED_F_NO_NOTIFY);

            // Populate RVQ (Remote TX -> Host RX) with 32 device-writable 512B buffers
            let rvq_desc = (RVQ_VRING_ADDR + VRING_DESC_OFFSET) as *mut VringDesc;
            let rvq_avail_ring = (RVQ_VRING_ADDR + VRING_AVAIL_OFFSET + 4) as *mut u16;
            for i in 0..NUM_DESC {
                write_volatile(
                    rvq_desc.add(i),
                    VringDesc {
                        addr: (RVQ_BUF_BASE + i * BUF_SIZE) as u64,
                        len: BUF_SIZE as u32,
                        flags: VRING_DESC_F_WRITE,
                        next: VQ_RING_DESC_CHAIN_END,
                    },
                );
                write_volatile(rvq_avail_ring.add(i), i as u16);
            }
            let rvq_avail_idx = (RVQ_VRING_ADDR + VRING_AVAIL_OFFSET + 2) as *mut u16;
            write_volatile(rvq_avail_idx, NUM_DESC as u16);

            // Mark VirtIO device status as DRIVER_OK (0x04)
            fence(Ordering::SeqCst);
            write_volatile(VDEV_STATUS_ADDR as *mut u8, VIRTIO_CONFIG_STATUS_DRIVER_OK);
            fence(Ordering::SeqCst);
        }

        // 4. Configure IPC peripheral: Event 0 triggers Channel 0 (TX), Event 1 waits on Channel 1 (RX)
        let mut ipc = Ipc::new(ipc_peri, irqs);
        ipc.event0.configure_trigger([IpcChannel::Channel0]);
        ipc.event1.configure_wait([IpcChannel::Channel1]);

        // 5. Release Network Core from reset so `hci_ipc` starts
        pac::RESET
            .network()
            .forceoff()
            .write(|w| w.set_forceoff(Forceoff::Release));

        Self {
            tx: Mutex::new(RefCell::new(TxState {
                tx_event: ipc.event0,
                svq_avail_idx: 0,
                remote_ept_addr: LOCAL_EPT_ADDR,
            })),
            rx: Mutex::new(RefCell::new(RxState {
                rx_event: ipc.event1,
                rvq_used_cons_idx: 0,
                rvq_avail_idx: NUM_DESC as u16,
            })),
            bound_signal: Signal::new(),
        }
    }

    async fn send_rpmsg_packet(&self, dst: u32, payload: &[u8]) -> Result<(), IpcHciError> {
        if payload.len() > BUF_SIZE - core::mem::size_of::<RpmsgHdr>() {
            return Err(IpcHciError::BufferTooSmall);
        }

        let tx_guard = self.tx.lock().await;
        loop {
            let used_idx = unsafe {
                let svq_used_idx = (SVQ_VRING_ADDR + VRING_USED_OFFSET + 2) as *const u16;
                read_volatile(svq_used_idx)
            };
            let avail_idx = tx_guard.borrow().svq_avail_idx;
            if avail_idx.wrapping_sub(used_idx) < NUM_DESC as u16 {
                break;
            }
            embassy_time::Timer::after_micros(50).await;
        }

        let mut tx = tx_guard.borrow_mut();
        let slot = (tx.svq_avail_idx as usize) & (NUM_DESC - 1);
        let buf_addr = SVQ_BUF_BASE + slot * BUF_SIZE;

        unsafe {
            let hdr_ptr = buf_addr as *mut RpmsgHdr;
            write_volatile(
                hdr_ptr,
                RpmsgHdr {
                    src: LOCAL_EPT_ADDR,
                    dst,
                    reserved: 0,
                    len: payload.len() as u16,
                    flags: 0,
                },
            );
            let data_ptr = (buf_addr + core::mem::size_of::<RpmsgHdr>()) as *mut u8;
            core::ptr::copy_nonoverlapping(payload.as_ptr(), data_ptr, payload.len());

            let svq_desc = (SVQ_VRING_ADDR + VRING_DESC_OFFSET) as *mut VringDesc;
            write_volatile(
                svq_desc.add(slot),
                VringDesc {
                    addr: buf_addr as u64,
                    len: BUF_SIZE as u32,
                    flags: 0,
                    next: VQ_RING_DESC_CHAIN_END,
                },
            );

            let svq_avail_ring = (SVQ_VRING_ADDR + VRING_AVAIL_OFFSET + 4) as *mut u16;
            write_volatile(svq_avail_ring.add(slot), slot as u16);
            fence(Ordering::SeqCst);

            tx.svq_avail_idx = tx.svq_avail_idx.wrapping_add(1);
            let svq_avail_idx_ptr = (SVQ_VRING_ADDR + VRING_AVAIL_OFFSET + 2) as *mut u16;
            write_volatile(svq_avail_idx_ptr, tx.svq_avail_idx);
            fence(Ordering::SeqCst);
        }

        tx.tx_event.trigger();
        Ok(())
    }

    fn return_rvq_buffer(rx: &mut RxState<'d>, desc_idx: u16) {
        let slot = (rx.rvq_avail_idx as usize) & (NUM_DESC - 1);
        unsafe {
            let rvq_desc = (RVQ_VRING_ADDR + VRING_DESC_OFFSET) as *mut VringDesc;
            write_volatile(
                rvq_desc.add(desc_idx as usize),
                VringDesc {
                    addr: (RVQ_BUF_BASE + (desc_idx as usize) * BUF_SIZE) as u64,
                    len: BUF_SIZE as u32,
                    flags: VRING_DESC_F_WRITE,
                    next: VQ_RING_DESC_CHAIN_END,
                },
            );

            let rvq_avail_ring = (RVQ_VRING_ADDR + VRING_AVAIL_OFFSET + 4) as *mut u16;
            write_volatile(rvq_avail_ring.add(slot), desc_idx);
            fence(Ordering::SeqCst);

            rx.rvq_avail_idx = rx.rvq_avail_idx.wrapping_add(1);
            let rvq_avail_idx_ptr = (RVQ_VRING_ADDR + VRING_AVAIL_OFFSET + 2) as *mut u16;
            write_volatile(rvq_avail_idx_ptr, rx.rvq_avail_idx);
            fence(Ordering::SeqCst);
        }
    }
}

impl ErrorType for Nrf5340HciTransport<'_> {
    type Error = IpcHciError;
}

impl Transport for Nrf5340HciTransport<'_> {
    async fn read<'a, P: PacketToHost<'a>>(&self, rx_buf: &'a mut [u8]) -> Result<P, Self::Error> {
        let rx_guard = self.rx.lock().await;
        loop {
            let used_idx = unsafe {
                let rvq_used_idx = (RVQ_VRING_ADDR + VRING_USED_OFFSET + 2) as *const u16;
                read_volatile(rvq_used_idx)
            };

            let cons_idx = rx_guard.borrow().rvq_used_cons_idx;
            if cons_idx == used_idx {
                rx_guard.borrow_mut().rx_event.wait().await;
                continue;
            }

            let used_slot = (cons_idx as usize) & (NUM_DESC - 1);
            let used_elem = unsafe {
                let rvq_used_ring = (RVQ_VRING_ADDR + VRING_USED_OFFSET + 4) as *const VringUsedElem;
                read_volatile(rvq_used_ring.add(used_slot))
            };
            rx_guard.borrow_mut().rvq_used_cons_idx = cons_idx.wrapping_add(1);

            let desc_idx = used_elem.id as u16;
            let buf_addr = unsafe {
                let rvq_desc = (RVQ_VRING_ADDR + VRING_DESC_OFFSET) as *const VringDesc;
                read_volatile(rvq_desc.add(desc_idx as usize)).addr as usize
            };

            let hdr = unsafe { read_volatile(buf_addr as *const RpmsgHdr) };
            let data_ptr = (buf_addr + core::mem::size_of::<RpmsgHdr>()) as *const u8;
            let payload_len = (hdr.len as usize).min(BUF_SIZE - core::mem::size_of::<RpmsgHdr>());

            // Handle OpenAMP RPMsg Name Service announcement ("nrf_bt_hci")
            if hdr.dst == RPMSG_NS_EPT_ADDR && payload_len >= core::mem::size_of::<RpmsgNsMsg>() {
                let ns_msg = unsafe { read_volatile(data_ptr as *const RpmsgNsMsg) };
                Self::return_rvq_buffer(&mut rx_guard.borrow_mut(), desc_idx);

                // Send empty RPMsg bind-acknowledgement packet to `cpunet`
                let _ = self.send_rpmsg_packet(ns_msg.addr, &[]).await;
                self.bound_signal.signal(ns_msg.addr);
                continue;
            }

            // Handle empty RPMsg bind-confirmation packet
            if payload_len == 0 {
                Self::return_rvq_buffer(&mut rx_guard.borrow_mut(), desc_idx);
                self.bound_signal.signal(hdr.src);
                continue;
            }

            // Parse H4-prefixed HCI packet (`[PacketKind, ...hci_payload]`)
            let payload = unsafe { core::slice::from_raw_parts(data_ptr, payload_len) };
            let mut reader = payload;
            let kind_res = PacketKind::read(&mut reader);
            let pkt_res = match kind_res {
                Ok(kind) => P::read_hci(kind, &mut reader, rx_buf).map_err(|_| IpcHciError::InvalidPacket),
                Err(_) => Err(IpcHciError::InvalidPacket),
            };

            Self::return_rvq_buffer(&mut rx_guard.borrow_mut(), desc_idx);
            if let Ok(tx_guard) = self.tx.try_lock() {
                tx_guard.borrow().tx_event.trigger();
            }

            return pkt_res;
        }
    }

    async fn write<P: PacketToController>(&self, tx_pkt: &P) -> Result<(), Self::Error> {
        // Ensure the RPMsg endpoint on `cpunet` has bound before sending the first HCI command
        if self.bound_signal.signaled() {
            let remote_addr = self.bound_signal.wait().await;
            self.tx.lock().await.borrow_mut().remote_ept_addr = remote_addr;
            self.bound_signal.signal(remote_addr);
        } else {
            let remote_addr = self.bound_signal.wait().await;
            self.tx.lock().await.borrow_mut().remote_ept_addr = remote_addr;
            self.bound_signal.signal(remote_addr);
        }

        let mut hci_buf = [0u8; BUF_SIZE - core::mem::size_of::<RpmsgHdr>()];
        let with_ind = WithIndicator::new(tx_pkt);
        let total_len = with_ind.size();
        if total_len > hci_buf.len() {
            return Err(IpcHciError::BufferTooSmall);
        }

        let mut slice = &mut hci_buf[..total_len];
        with_ind.write_hci(&mut slice).map_err(|_| IpcHciError::Io)?;

        let dst = self.tx.lock().await.borrow().remote_ept_addr;
        self.send_rpmsg_packet(dst, &hci_buf[..total_len]).await
    }
}

/// Create a `ChaCha12Rng` seeded from the nRF5340 hardware unique `FICR.INFO.DEVICEID`.
#[allow(dead_code)]
pub fn create_seeded_rng() -> ChaCha12Rng {
    let ficr = embassy_nrf::pac::FICR;
    let id0 = ficr.info().deviceid(0).read();
    let id1 = ficr.info().deviceid(1).read();
    let mut seed = [0u8; 32];
    seed[0..4].copy_from_slice(&id0.to_le_bytes());
    seed[4..8].copy_from_slice(&id1.to_le_bytes());
    seed[8..12].copy_from_slice(&id0.to_be_bytes());
    seed[12..16].copy_from_slice(&id1.to_be_bytes());
    ChaCha12Rng::from_seed(seed)
}

/// Read the 6-byte random static BLE address from nRF5340 `FICR.INFO.DEVICEID`.
pub fn read_ble_addr() -> [u8; 6] {
    let ficr = embassy_nrf::pac::FICR;
    let low = ficr.info().deviceid(0).read().to_le_bytes();
    let high = ficr.info().deviceid(1).read().to_le_bytes();
    let mut addr = [low[0], low[1], low[2], low[3], high[0], high[1]];
    // Set two MSBs to 11b per Bluetooth Core Spec for Random Static Address
    addr[5] |= 0xc0;
    addr
}
