/** Between two songs the players say that they are paused, normally for less than a second. */
export const STOP_DELAY = 2000;

/** Says at once that something started, but only says that it stopped if it stays like that. */
export class SlowToStop {
  private value = false;
  private timer: ReturnType<typeof setTimeout> | null = null;

  constructor(private onChange: (value: boolean) => void) {}

  update(value: boolean): void {
    if (value) {
      if (this.timer) clearTimeout(this.timer);
      this.timer = null;
      this.set(true);
    } else if (this.value && !this.timer) {
      this.timer = setTimeout(() => {
        this.timer = null;
        this.set(false);
      }, STOP_DELAY);
    }
  }

  private set(value: boolean): void {
    if (value === this.value) return;
    this.value = value;
    this.onChange(value);
  }
}
