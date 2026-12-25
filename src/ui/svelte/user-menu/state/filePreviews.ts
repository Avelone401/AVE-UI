const EXTENSIONS_WITH_PREVIEW = new Set([
  ...["avif", "bmp", "gif", "heic", "heif", "jfif", "jpeg", "jpg", "png", "tif", "tiff", "webp"],
  ...["avi", "m4v", "mkv", "mov", "mp4", "mpeg", "mpg", "webm", "wmv"],
  "pdf",
]);

/** If the system can probably make a small picture of the content of the file. */
export function hasPreview(path: string): boolean {
  const [, extension] = path.toLowerCase().match(/\.([^.\\/]+)$/) ?? [];
  return !!extension && EXTENSIONS_WITH_PREVIEW.has(extension);
}
