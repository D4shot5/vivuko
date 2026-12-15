export const DLL_EXPORT_LIMIT = 65_535;

export function dllExports(file: Uint8Array): number {
  const view = new DataView(file.buffer, file.byteOffset, file.byteLength);
  const signature = view.getUint32(0x3c, true);
  const sectionCount = view.getUint16(signature + 6, true);
  const optionalSize = view.getUint16(signature + 20, true);
  const optional = signature + 24;
  const exportTable = view.getUint32(optional + 112, true);
  for (let index = 0; index < sectionCount; index++) {
    const section = optional + optionalSize + index * 40;
    const address = view.getUint32(section + 12, true);
    const size = view.getUint32(section + 16, true);
    if (exportTable >= address && exportTable < address + size) {
      const directory = view.getUint32(section + 20, true) + exportTable - address;
      return view.getUint32(directory + 20, true);
    }
  }
  throw new Error("no export table found");
}
