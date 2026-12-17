// After editing the SVG, run npm ci in cloud, then node scripts/icon.mjs from the repo root.
// Commit the ICO so a normal desktop build only needs Rust and the Windows tools.
import { createRequire } from 'node:module'
import { readFileSync, writeFileSync } from 'node:fs'

const sharp = createRequire(new URL('../cloud/package.json', import.meta.url))('sharp')
const svg = readFileSync(new URL('../cloud/web/mark.svg', import.meta.url))
const sizes = [16, 20, 24, 32, 40, 48, 64, 96, 128, 256]
const directory = Buffer.alloc(6 + sizes.length * 16)
directory.writeUInt16LE(1, 2)
directory.writeUInt16LE(sizes.length, 4)
const images = []
let offset = directory.length
for (const [index, size] of sizes.entries()) {
  const image = await sharp(svg, { density: 576 }).resize(size).png().toBuffer()
  const entry = 6 + index * 16
  directory[entry] = directory[entry + 1] = size % 256
  directory.writeUInt16LE(1, entry + 4)
  directory.writeUInt16LE(32, entry + 6)
  directory.writeUInt32LE(image.length, entry + 8)
  directory.writeUInt32LE(offset, entry + 12)
  images.push(image)
  offset += image.length
}
writeFileSync(new URL('../assets/skrinsut.ico', import.meta.url), Buffer.concat([directory, ...images]))
