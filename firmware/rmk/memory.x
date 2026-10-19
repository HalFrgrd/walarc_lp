MEMORY
{
  /* nRF5340 Application Core under MCUboot:
   * - 0x0000_0000..0x0001_0000: MCUboot bootloader (64 KB)
   * - 0x0001_0000..0x0001_0200: MCUboot image header (512 B)
   * - 0x0001_0200..0x0007_E000: Application slot0 (439 KB)
   * - 0x2000_0000..0x2007_0000: App Core SRAM (448 KB; 0x2007_0000..0x2008_0000 reserved for IPC shared SRAM)
   */
  FLASH : ORIGIN = 0x00010200, LENGTH = 439K
  RAM   : ORIGIN = 0x20000000, LENGTH = 448K
}
