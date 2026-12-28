// Which tones of ember the parts of one chart have, by how many there are: as far from each other as they can be.
const TAKEN = [[], [3], [2, 5], [1, 3, 5], [1, 3, 4, 6], [1, 2, 3, 5, 6], [1, 2, 3, 4, 5, 6]]
/** The names of the tones of so many parts; beyond six they begin again. */
export const tones = (n: number) => Array.from({ length: n }, (_, k) => `tone-${(TAKEN[n] ?? TAKEN[6])[k % 6]}`)
