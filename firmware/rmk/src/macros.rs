//! Hardware initialization and direct-pin matrix configuration macros for Walarc (nRF5340).

/// Convert a 2D array of optional nRF GPIO peripherals into a 2D array of `Option<Input>` pins
/// configured with internal pull-up resistors (active-low direct switch matrix).
macro_rules! config_matrix_direct_pins_nrf {
    (peripherals: $p:ident, direct_pins: [$([$($pin:tt),+ $(,)?]),+ $(,)?]) => {
        {
            [
                $(
                    [
                        $(
                            config_matrix_direct_pin_item!($p, $pin)
                        ),+
                    ]
                ),+
            ]
        }
    };
}

macro_rules! config_matrix_direct_pin_item {
    ($p:ident, _) => {
        None
    };
    ($p:ident, $pin:ident) => {
        Some(embassy_nrf::gpio::Input::new($p.$pin, embassy_nrf::gpio::Pull::Up))
    };
}

/// Configure nRF5340 Application Core clocks, 32 MHz HFXO internal load capacitors (15.5 pF
/// on Holyiot-20046), DCDC regulators (HV 3.0V + Main + Radio), and instruction/data cache.
pub fn init_nrf5340_peripherals() -> embassy_nrf::Peripherals {
    use embassy_nrf::config::{Config as NrfConfig, HfclkSource, LfclkSource, ReghVoltage};
    use embassy_nrf::pac;

    // Ensure Cortex-M33 VTOR points to the MCUboot slot0 vector table at 0x0001_0200
    unsafe {
        (*cortex_m::peripheral::SCB::PTR).vtor.write(0x0001_0200);
    }

    // Enable instruction & data cache on Application Core
    pac::CACHE.enable().write(|w| w.set_enable(true));

    // Configure 32 MHz HFXO internal load capacitors to 15.5 pF (HFXO_CAP_VAL_X2 = 31)
    // using factory calibration from FICR.XOSC32MTRIM (per nRF5340 PS & walarc.dtsi).
    let xosc32mtrim = pac::FICR.xosc32mtrim().read();
    let slope_raw = xosc32mtrim.slope() as i32;
    // Sign-extend 5-bit two's complement slope
    let slope = (slope_raw ^ 0x10) - 0x10;
    let offset = xosc32mtrim.offset() as i32;
    let hfxo_cap_val_x2: i32 = 31; // 15.5 pF * 2
    let capvalue = (((slope + 56) * (hfxo_cap_val_x2 - 14) + ((offset - 8) << 4) + 32) >> 6)
        .clamp(0, 0x1f) as u8;
    pac::OSCILLATORS.xosc32mcaps().write(|w| {
        w.set_capvalue(capvalue);
        w.set_enable(true);
    });

    let mut nrf_config = NrfConfig::default();
    nrf_config.hfclk_source = HfclkSource::ExternalXtal;
    nrf_config.lfclk_source = LfclkSource::InternalRC;
    nrf_config.dcdc.regh = true;
    nrf_config.dcdc.regh_voltage = Some(ReghVoltage::_3V0);
    nrf_config.dcdc.regmain = true;
    nrf_config.dcdc.regradio = true;

    embassy_nrf::init(nrf_config)
}

/// nRF5340 hardware watchdog (`WDT0`) wrapper implementing `rmk::watchdog::WatchdogFeed`.
pub struct Nrf5340Watchdog {
    handle: embassy_nrf::wdt::WatchdogHandle,
}

impl Nrf5340Watchdog {
    pub fn default_runner(
        wdt: embassy_nrf::Peri<'static, embassy_nrf::peripherals::WDT0>,
    ) -> rmk::watchdog::WatchdogRunner<Self> {
        use embassy_nrf::wdt;
        let mut config = wdt::Config::default();
        config.timeout_ticks = 327680; // 10s at 32768 Hz
        config.action_during_debug_halt = wdt::HaltConfig::Pause;
        config.action_during_sleep = wdt::SleepConfig::Run;
        let (_driver, [handle]) = wdt::Watchdog::try_new(wdt, config).expect("WDT0 already active");
        rmk::watchdog::WatchdogRunner::new(Self { handle }, embassy_time::Duration::from_secs(5))
    }
}

impl rmk::watchdog::WatchdogFeed for Nrf5340Watchdog {
    fn feed(&mut self) {
        self.handle.pet();
    }
}

/// nRF5340 SAADC battery voltage poller implementing `rmk::core_traits::Runnable`.
pub struct Nrf5340BatteryAdc<'a> {
    saadc: embassy_nrf::saadc::Saadc<'a, 1>,
    polling_interval: embassy_time::Duration,
}

impl<'a> Nrf5340BatteryAdc<'a> {
    pub fn new(
        saadc: embassy_nrf::saadc::Saadc<'a, 1>,
        polling_interval: embassy_time::Duration,
    ) -> Self {
        Self {
            saadc,
            polling_interval,
        }
    }
}

impl rmk::core_traits::Runnable for Nrf5340BatteryAdc<'_> {
    async fn run(&mut self) -> ! {
        let mut sample = [0i16; 1];
        loop {
            self.saadc.sample(&mut sample).await;
            let mv = (u32::from(sample[0].max(0) as u16) * 3600 / 4096) as u16;
            rmk::event::publish_event(rmk::event::BatteryAdcEvent(mv));
            embassy_time::Timer::after(self.polling_interval).await;
        }
    }
}
