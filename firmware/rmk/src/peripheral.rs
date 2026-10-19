#![no_std]
#![no_main]

#[macro_use]
mod macros;
mod ble_ipc;

use bt_hci::controller::ExternalController;
use defmt::info;
use defmt_rtt as _;
use embassy_executor::Spawner;
use embassy_nrf::gpio::{Level, Output, OutputDrive};
use embassy_nrf::interrupt::{self, InterruptExt};
use embassy_nrf::nvmc::Nvmc;
use embassy_nrf::peripherals::{IPC, SAADC};
use embassy_nrf::saadc::{self, AnyInput, Input as _, Saadc};
use embassy_nrf::{Peri, bind_interrupts, ipc};
use panic_probe as _;
use rmk::config::StorageConfig;
use rmk::debounce::default_debouncer::DefaultDebouncer;
use rmk::futures::future::join3;
use rmk::input_device::battery::BatteryProcessor;
use rmk::matrix::direct_pin::DirectPinMatrix;
use rmk::run_all;
use rmk::split::peripheral::run_rmk_split_peripheral;
use rmk::storage::{async_flash_wrapper, new_storage_without_keymap};

use crate::ble_ipc::{HCI_SLOTS, Nrf5340HciTransport, read_ble_addr};
use crate::macros::{Nrf5340BatteryAdc, Nrf5340Watchdog};

bind_interrupts!(struct Irqs {
    SAADC => saadc::InterruptHandler;
    IPC => ipc::InterruptHandler<IPC>;
});

fn init_adc(adc_pin: AnyInput, adc: Peri<'static, SAADC>) -> Saadc<'static, 1> {
    let config = saadc::Config::default();
    let channel_cfg = saadc::ChannelConfig::single_ended(adc_pin.degrade_saadc());
    interrupt::SAADC.set_priority(interrupt::Priority::P3);
    saadc::Saadc::new(adc, Irqs, config, [channel_cfg])
}

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    info!("Starting Walarc RMK Peripheral (Right Half, nRF5340)");

    // 1. Initialize nRF5340 Application Core clocks (32MHz HFXO w/ 15.5pF internal caps + RC LFCLK) & DCDC (3.0V HV)
    let p = macros::init_nrf5340_peripherals();

    // 2. Enable 3.3V peripheral rail (`VPERIPH_EN` on P0.06 for Right Half)
    let _vperiph_en = Output::new(p.P0_06, Level::High, OutputDrive::Standard);

    // 3. Initialize dual-core BLE HCI IPC transport to Network Core (`hci_ipc`)
    let hci_transport = Nrf5340HciTransport::new(p.IPC, Irqs);
    let ble_ctl = ExternalController::<_, HCI_SLOTS>::new(hci_transport);

    // 4. Initialize Battery ADC (`P0.28` / `AIN7`, 2:1 voltage divider: 1M / 1M)
    let adc_pin = p.P0_28.degrade_saadc();
    let saadc = init_adc(adc_pin, p.SAADC);
    saadc.calibrate().await;

    // 5. Configure Right Half 22 direct switch pins (5 rows x 5 cols, active-low with pull-ups)
    let direct_pins = config_matrix_direct_pins_nrf!(
        peripherals: p,
        direct_pins: [
            [P1_10, P0_26, P0_25, P0_24, P1_08],
            [P0_23, P1_05, P1_07, P1_12, P1_06],
            [P0_08, P0_09, P0_19, P1_03, P1_04],
            [P0_13, P0_16, P0_17, P0_11, P0_10],
            [P0_14, P0_15, _,     _,     _    ],
        ]
    );

    // 6. Initialize internal flash (`NVMC`) for split peer address storage (last 64 KB at 0x000F_0000)
    let storage_config = StorageConfig {
        start_addr: 0x000F_0000,
        num_sectors: 16,
        ..Default::default()
    };
    let flash = async_flash_wrapper(Nvmc::new(p.NVMC));
    let mut storage = new_storage_without_keymap(flash, storage_config).await;

    // 7. Initialize DirectPinMatrix (5x5 on Peripheral)
    let debouncer = DefaultDebouncer::new();
    let mut matrix = DirectPinMatrix::<_, _, 5, 5, 25>::new(direct_pins, debouncer, true);

    // 8. Initialize Battery ADC polling and 2:1 voltage divider processor
    let mut adc_device = Nrf5340BatteryAdc::new(saadc, embassy_time::Duration::from_secs(30));
    let mut battery_processor = BatteryProcessor::new(1000, 2000);

    let mut watchdog_runner = Nrf5340Watchdog::default_runner(p.WDT0);

    join3(
        run_all!(matrix, adc_device, storage, watchdog_runner),
        run_all!(battery_processor),
        run_rmk_split_peripheral(0, ble_ctl, read_ble_addr()),
    )
    .await;
}
