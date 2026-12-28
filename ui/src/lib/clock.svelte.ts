// One clock for all pages: silence and age are counted by it, every ten seconds.
class Clock {
  now = $state(Date.now())
  constructor() {
    setInterval(() => (this.now = Date.now()), 10_000)
  }
}
export const clock = new Clock()
