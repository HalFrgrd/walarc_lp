# Walarc keyboard

I'd recommend reading https://halfrigaard.com/blog/walarc/.

## Design goals
- Low profile aluminium case keyboard with top and bottom cases
- All components are easy to solder.
    - Meaning it can be done using a fine tipped soldering iron.
    - There should not be any qfn, wlcsp, LGA style pads.
    - USB-C connectors are through hole or only have a few pins.
- Low power display
- Extensible module system (possible trackpad)
- Magnets to hold sides together for storage
- Reed switches and magnets to auto turn off when folded (Not implemented but I have BLE RSSI proximity based sensing instead)

## Ordering
- 3d models: /home/hal/projects/walarc_lp/hardware/order
- You can 3d print the case, but you should use the 3d printing version of the case instead: https://cad.onshape.com/documents/992153ccb88739ae7d7422e2/w/85fa67f8c27e275373c7b3b7/e/caae2d2dbf0cb04f41fe17a4?renderMode=0&uiState=6b0afc614e35128dd1f9b147
- Most things should be available for ordering via JLCPCB, LCSC, JLC3DP, JLCCNC.
- Happy to help anyone who wants to build one!

## Components

- MCU: Holyiot 20046
    - nRF5340 Dual-Core module (Cortex-M33 Application Core + Cortex-M33 Network Core) with castellated pads. Enables direct switch-to-GPIO connections without matrix diodes.
    - Onboard crystals: 32 MHz high-frequency crystal (`Y1`) + 32.768 kHz low-frequency crystal (`X1`) for high-accuracy Bluetooth timing.
    - Integrated DC/DC inductors and capacitors for both VREGMAIN and VREGH.
    - Built-in `VDDH` High Voltage regulator input connected directly to `VSYS` (LiPo / USB power).
    - Flashing & Firmware Guide: See [firmware/README.md](firmware/README.md) for critical `probe-rs` dual-core flashing instructions (PR #4233) and MCUboot USB serial recovery.

- Module pin header / socket
    - The height between the module pcb and the main pcb is 8.5mm (if sunken) or 9.5mm if not.
    Not sure which pin header / socket combo works best to make up this height
    So getting some https://www.lcsc.com/category/792.html?sid=20E182E72AAA19611EE34C4F3D9689E0 to try would be good. 1.27mm 2x05pin smt vertical 
    https://www.lcsc.com/category/793.html?sid=74A0A54B3D8D1E38FECCAA5AD7084CF6 pin sockets
    - https://www.lcsc.com/datasheet/C5382952.pdf?spm=wm.fly.bg.10.pdf___wm.ssy.tc.1.tz&lcsc_vid=E1EPBAVeQ1EPX11QRFVeV1VWR1cIVFVXTlRXVAZQRFYxVlNeT1dcVl1eRlBcVTsOAxUeFF5JWBYZEEoKFBINSQcJGk4%3D seems pretty versatile. there a few different sizes. and it starts failry tall.

- Track pad: MTCH6102
    - This comes in a SSOP package for easy soldering.
    - Seems to be quite low power ~12uA when it is standby.
    - I'll need a 4 layer board since the idea with the hatching is to have cols on one layer and rows on another.
    Since I want the entire pcb to be the trackpad, I need a 4 layer board. Cols on top layer, rows on layer beneath it, gnd plane, then electronics.
    - Tented vias?
    - cover in a gliding surface? Screen protector?
    - Zephyr stuff here: https://github.com/Sens-Wear/firmware/blob/main/README.md

## Inspired by
- [LP44_split](https://github.com/juncho26/LP44_Split)
- [delta-omega](https://github.com/unspecworks/delta-omega)
