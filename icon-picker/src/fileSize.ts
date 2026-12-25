const UNITS = ["B", "KB", "MB", "GB", "TB"]

/** A size as Explorer would write it, with fewer decimals the larger the number: `1.25 MB`, `14.2 KB`, `512 B`. */
export function describeFileSize(bytes: number): string {
  let size = bytes
  let unit = 0
  while (size >= 1024 && unit < UNITS.length - 1) {
    size /= 1024
    unit += 1
  }
  const maximumFractionDigits = unit === 0 || size >= 100 ? 0 : size >= 10 ? 1 : 2
  return `${size.toLocaleString("en", { maximumFractionDigits })} ${UNITS[unit]}`
}
