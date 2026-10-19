#![no_std]
#![no_main]

#[macro_use]
mod macros;
mod ble_ipc;
mod keymap;
mod vial;

use bt_hci::controller::ExternalController;
use defmt::info;
use defmt_rtt as _;
use embassy_executor::Spawner;
use embassy_nrf::gpio::{Level, Output, OutputDrive};
use embassy_nrf::interrupt::{self, InterruptExt};
use embassy_nrf::nvmc::Nvmc;
use embassy_nrf::peripherals::{IPC, SAADC, USBD};
use embassy_nrf::saadc::{self, AnyInput, Input as _, Saadc};
use embassy_nrf::usb::Driver;
use embassy_nrf::usb::vbus_detect::HardwareVbusDetect;
use embassy_nrf::{Peri, bind_interrupts, ipc, usb};
use panic_probe as _;
use rmk::ble::BleTransport;
use rmk::config::{
    BleBatteryConfig, DeviceConfig, PositionalConfig, RmkConfig, StorageConfig, VialConfig,
};
use rmk::debounce::default_debouncer::DefaultDebouncer;
use rmk::host::HostService;
use rmk::input_device::battery::BatteryProcessor;
use rmk::keyboard::Keyboard;
use rmk::matrix::direct_pin::DirectPinMatrix;
use rmk::split::PeripheralMatrixConfig;
use rmk::storage::async_flash_wrapper;
use rmk::usb::UsbTransport;
use rmk::{KeymapData, initialize_keymap_and_storage, run_all};
use vial::{VIAL_KEYBOARD_DEF, VIAL_KEYBOARD_ID};

use crate::ble_ipc::{HCI_SLOTS, Nrf5340HciTransport, read_ble_addr};
use crate::macros::{Nrf5340BatteryAdc, Nrf5340Watchdog};

bind_interrupts!(struct Irqs {
    USBD => usb::InterruptHandler<USBD>;
    SAADC => saadc::InterruptHandler;
    IPC => ipc::InterruptHandler<IPC>;
    USBREGULATOR => usb::vbus_detect::InterruptHandler;
});

fn init_adc(adc_pin: AnyInput, adc: Peri<'static, SAADC>) -> Saadc<'static, 1> {
    let config = saadc::Config::default();
    let channel_cfg = saadc::ChannelConfig::single_ended(adc_pin.degrade_saadc());
    interrupt::SAADC.set_priority(interrupt::Priority::P3);
    saadc::Saadc::new(adc, Irqs, config, [channel_cfg])
}

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    info!("Starting Walarc RMK Central (Left Half, nRF5340)");

    // 1. Initialize nRF5340 Application Core clocks (32MHz HFXO w/ 15.5pF internal caps + RC LFCLK) & DCDC (3.0V HV)
    let p = macros::init_nrf5340_peripherals();

    // 2. Enable 3.3V peripheral rail (`VPERIPH_EN` on P0.17 for Left Half)
    let _vperiph_en = Output::new(p.P0_17, Level::High, OutputDrive::Standard);

    // 3. Initialize dual-core BLE HCI IPC transport to Network Core (`hci_ipc`)
    let hci_transport = Nrf5340HciTransport::new(p.IPC, Irqs);
    let ble_ctl = ExternalController::<_, HCI_SLOTS>::new(hci_transport);

    // 4. Initialize USB driver
    let usb_driver = Driver::new(p.USBD, Irqs, HardwareVbusDetect::new(Irqs));

    // 5. Initialize internal flash (`NVMC`) for persistent storage (last 64 KB at 0x000F_0000)
    let flash = async_flash_wrapper(Nvmc::new(p.NVMC));

    // 6. Initialize Battery ADC (`P0.28` / `AIN7`, 2:1 voltage divider: 1M / 1M)
    let adc_pin = p.P0_28.degrade_saadc();
    let saadc = init_adc(adc_pin, p.SAADC);
    saadc.calibrate().await;

    // 7. Configure Left Half 22 direct switch pins (5 rows x 5 cols, active-low with pull-ups)
    let direct_pins = config_matrix_direct_pins_nrf!(
        peripherals: p,
        direct_pins: [
            [P1_14, P1_13, P1_11, P0_30, P0_31],
            [P1_03, P0_06, P0_02, P0_05, P1_00],
            [P0_09, P0_08, P0_10, P0_11, P0_12],
            [P1_10, P0_16, P0_13, P0_14, P0_15],
            [_,     _,     _,     P0_29, P0_27],
        ]
    );

    let keyboard_device_config = DeviceConfig {
        vid: 0x1d50,
        pid: 0x615e,
        manufacturer: "Walarc",
        product_name: "Walarc",
        ..DeviceConfig::default()
    };
    let vial_config = VialConfig::new(VIAL_KEYBOARD_ID, VIAL_KEYBOARD_DEF, &[(0, 0), (0, 4)]);
    let ble_battery_config = BleBatteryConfig { enabled: true };
    let storage_config = StorageConfig {
        start_addr: 0x000F_0000,
        num_sectors: 16,
        ..Default::default()
    };
    let rmk_config = RmkConfig {
        device_config: keyboard_device_config,
        vial_config,
        ble_battery_config,
        storage_config,
    };

    // 8. Initialize keymap, behavior config, and persistent storage
    let mut keymap_data = KeymapData::new(keymap::get_default_keymap());
    let mut behavior_config = keymap::get_behavior_config();
    let key_config = PositionalConfig::default();
    let (keymap, mut storage) = initialize_keymap_and_storage(
        &mut keymap_data,
        flash,
        &storage_config,
        &mut behavior_config,
        &key_config,
    )
    .await;

    // 9. Initialize DirectPinMatrix (5x5 on Central), Keyboard, and HostService
    let debouncer = DefaultDebouncer::new();
    let mut matrix = DirectPinMatrix::<_, _, 5, 5, 25>::new(direct_pins, debouncer, true);
    let mut keyboard = Keyboard::new(&keymap);
    let host_service = HostService::new(&keymap, &rmk_config);

    // 10. Initialize Battery ADC polling and 2:1 voltage divider processor
    let mut adc_device = Nrf5340BatteryAdc::new(saadc, embassy_time::Duration::from_secs(30));
    let mut batt_proc = BatteryProcessor::new(1000, 2000);

    // 11. Initialize USB and BLE transports (Right Half is 5x5 at col_offset = 5)
    let mut usb_transport =
        UsbTransport::new(usb_driver, rmk_config.device_config.clone()).with_host_service(&host_service);
    let mut ble_transport = BleTransport::new(
        ble_ctl,
        read_ble_addr(),
        rmk_config,
        [PeripheralMatrixConfig {
            rows: 5,
            cols: 5,
            row_offset: 0,
            col_offset: 5,
        }],
    )
    .with_host_service(&host_service);

    let mut watchdog_runner = Nrf5340Watchdog::default_runner(p.WDT0);

    run_all!(
        matrix,
        adc_device,
        storage,
        usb_transport,
        ble_transport,
        batt_proc,
        keyboard,
        watchdog_runner
    )
    .await;
}
