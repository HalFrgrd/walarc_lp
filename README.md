

# Design goals
- Low profile aluminium case keyboard with top and bottom cases
- All components are easy to solder.
    - Meaning it can be done using a fine tipped soldering iron.
    - There should not be any qfn, wlcsp, LGA style pads.
    - USB-C connectors are through hole or only have a few pins.
- Low power display
- Extensible module system (possible trackpad)
- Magnets to hold sides together for storage
- Reed switches and magnets to auto turn off when folded


# Components

- MCU: Holyiot 20046
    - nrf5340 module that has many gpio all castellated (easy to solder). This enables the direct switch to gpio connections instead of matrix scanning.
    - Comes with the VDDH stuff already set up so it can be powered directly from lipo / usb.
    - Reasonably easy to procure


- Module pin header / socket
    - The height between the module pcb and the main pcb is 8.5mm (if sunken) or 9.5mm if not.
    Not sure which pin header / socket combo works best to make up this height
    So getting some https://www.lcsc.com/category/792.html?sid=20E182E72AAA19611EE34C4F3D9689E0 to try would be good. 1.27mm 2x05pin smt vertical 
    https://www.lcsc.com/category/793.html?sid=74A0A54B3D8D1E38FECCAA5AD7084CF6 pin sockets

# Inspired by
- [LP44_split](https://github.com/juncho26/LP44_Split)
- [delta-omega](https://github.com/unspecworks/delta-omega)
