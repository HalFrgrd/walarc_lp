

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

# Inspired by
- [LP44_split](https://github.com/juncho26/LP44_Split)
- [delta-omega](https://github.com/unspecworks/delta-omega)
