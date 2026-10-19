#!/usr/bin/env python3
"""Convert an ARM Cortex-M ELF linked at 0x00010200 into an MCUboot-wrapped image (.signed.bin)
with magic 0x96f3b83d, 0x200 header size, and SHA256 TLV trailer for Walarc Bootloader (smpmgr).
"""

import hashlib
import os
import shutil
import struct
import subprocess
import sys

IMAGE_MAGIC = 0x96F3B83D
HEADER_SIZE = 0x200
IMAGE_TLV_INFO_MAGIC = 0x6907
IMAGE_TLV_SHA256 = 0x10


def create_mcuboot_image(elf_path: str) -> str:
    raw_bin_path = f"{elf_path}.raw.bin"
    signed_bin_path = f"{elf_path}.signed.bin"

    objcopy = (
        shutil.which("llvm-objcopy")
        or shutil.which("rust-objcopy")
        or shutil.which("arm-none-eabi-objcopy")
    )
    if not objcopy:
        raise RuntimeError("Could not find llvm-objcopy or rust-objcopy in PATH")

    subprocess.run([objcopy, "-O", "binary", elf_path, raw_bin_path], check=True)

    with open(raw_bin_path, "rb") as f:
        payload = f.read()

    # Align payload to 4 bytes with 0xFF padding
    pad_len = (4 - (len(payload) % 4)) % 4
    if pad_len:
        payload += b"\xff" * pad_len

    img_size = len(payload)

    # Construct 32-byte MCUboot image_header struct, padded with zeros to 0x200 (512 bytes)
    hdr_struct = struct.pack(
        "<IIHHIIBBHII",
        IMAGE_MAGIC,  # ih_magic (0x96f3b83d)
        0,            # ih_load_addr
        HEADER_SIZE,  # ih_hdr_size (0x200)
        0,            # ih_protect_tlv_size
        img_size,     # ih_img_size
        0,            # ih_flags
        0,            # iv_major
        1,            # iv_minor
        0,            # iv_revision
        0,            # iv_build_num
        0,            # _pad1
    )
    header = hdr_struct.ljust(HEADER_SIZE, b"\x00")

    body = header + payload
    sha256_digest = hashlib.sha256(body).digest()

    # Construct TLV info header (4 bytes) + SHA256 TLV entry (4 + 32 bytes = 36 bytes) -> total 40 (0x28) bytes
    tlv_info = struct.pack("<HH", IMAGE_TLV_INFO_MAGIC, 4 + 4 + len(sha256_digest))
    tlv_sha256 = struct.pack("<BBH", IMAGE_TLV_SHA256, 0, len(sha256_digest)) + sha256_digest

    mcuboot_img = body + tlv_info + tlv_sha256

    with open(signed_bin_path, "wb") as f:
        f.write(mcuboot_img)

    print(f"[MCUboot] Created {signed_bin_path} ({len(mcuboot_img)} bytes, magic=0x96f3b83d)")
    return signed_bin_path


def main() -> None:
    args = sys.argv[1:]
    do_flash = False
    if "--flash" in args:
        do_flash = True
        args.remove("--flash")

    if not args:
        print("Usage: mcuboot.py [--flash] <path-to-elf>", file=sys.stderr)
        sys.exit(1)

    elf_path = args[0]
    signed_bin = create_mcuboot_image(elf_path)

    if do_flash:
        port = os.environ.get("SMPMGR_PORT", "/dev/ttyACM0")
        if os.path.exists(port):
            cmd = ["smpmgr", "--timeout", "5", "--port", port, "upgrade", signed_bin]
            print(f"[MCUboot] Flashing via: {' '.join(cmd)}")
            subprocess.run(cmd, check=True)
        else:
            print(f"\n[MCUboot] {port} not found. Put the keyboard in bootloader mode (press Reset SW21) and run:")
            print(f"  smpmgr --timeout 5 --port {port} upgrade {signed_bin}")


if __name__ == "__main__":
    main()
