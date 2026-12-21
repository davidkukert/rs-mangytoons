/**
 * When the viewer's interface is visible. It shows on activity (pointer
 * movement, a tap on the center, keyboard), hides after `delay` ms without
 * activity or when the reader scrolls forward, and never hides while
 * "pinned" (focus inside the bars, a panel open, the pointer over a bar).
 */
export class AutoHide {
  visible = true
  private timer: ReturnType<typeof setTimeout> | undefined
  private pins = new Set<string>()

  constructor(
    private readonly onChange: (visible: boolean) => void,
    private readonly delay = 3000,
    // wrapped: browsers throw "Illegal invocation" if the globals are called as methods
    private readonly timers: { set: (fn: () => void, ms: number) => ReturnType<typeof setTimeout>, clear: (t: ReturnType<typeof setTimeout> | undefined) => void } = {
      set: (fn, ms) => setTimeout(fn, ms),
      clear: t => clearTimeout(t),
    },
  ) {}

  /** Activity: show and restart the countdown. */
  show() {
    this.set(true)
    this.schedule()
  }

  hide() {
    if (this.pins.size) return
    this.timers.clear(this.timer)
    this.set(false)
  }

  toggle() {
    if (this.visible) this.hide()
    else this.show()
  }

  /** Scrolling forward hides the bars (they come back on activity). */
  scrolled(deltaY: number) {
    if (deltaY > 8) this.hide()
  }

  pin(key: string, on: boolean) {
    if (on) {
      this.pins.add(key)
      this.timers.clear(this.timer)
      this.set(true)
    }
    else if (this.pins.delete(key)) {
      this.schedule()
    }
  }

  dispose() {
    this.timers.clear(this.timer)
  }

  private schedule() {
    this.timers.clear(this.timer)
    if (this.pins.size) return
    this.timer = this.timers.set(() => this.set(false), this.delay)
  }

  private set(v: boolean) {
    if (v === this.visible) return
    this.visible = v
    this.onChange(v)
  }
}
