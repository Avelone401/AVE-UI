/**
 * Text ready to be compared by a search. It ignores the case, the accents and the difference
 * between the two kinds of "i" of Turkish, where "I" is the upper case of "ı" and "İ" of "i".
 */
export function foldText(text: string): string {
  return text
    .toLowerCase()
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .replaceAll("ı", "i");
}

export function matchesSearch(text: string, search: string): boolean {
  return foldText(text).includes(foldText(search));
}
