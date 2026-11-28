// Vector helpers for the assistant (embeddings are L2-normalised by the model, so cosine = dot product, but the
// functions stay correct for any input).

export function cosine(a: ArrayLike<number>, b: ArrayLike<number>): number {
  if (a.length !== b.length || a.length === 0) return 0;
  let dot = 0, na = 0, nb = 0;
  for (let i = 0; i < a.length; i++) { dot += a[i] * b[i]; na += a[i] * a[i]; nb += b[i] * b[i]; }
  return na > 0 && nb > 0 ? dot / Math.sqrt(na * nb) : 0;
}

/** Top-k items by cosine similarity to `q`. */
export function topK<T>(q: ArrayLike<number>, items: { v: ArrayLike<number>; item: T }[], k: number): { item: T; score: number }[] {
  return items.map((x) => ({ item: x.item, score: cosine(q, x.v) })).sort((a, b) => b.score - a.score).slice(0, k);
}
