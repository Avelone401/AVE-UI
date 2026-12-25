/** Time to stay over something before it reacts, similar to the one of the native taskbar. */
export const STAY_TIME = 500;

/** Notices when something that is being dragged stays over the same target. */
export class StayDetector<T> {
  private target: T | null = null;
  private timer: ReturnType<typeof setTimeout> | undefined;
  private readonly onStay: (target: T) => void;

  constructor(onStay: (target: T) => void) {
    this.onStay = onStay;
  }

  over(target: T | null): void {
    if (target === this.target) return;
    this.leave();
    if (target === null) return;
    this.target = target;
    this.timer = setTimeout(() => this.onStay(target), STAY_TIME);
  }

  leave(): void {
    clearTimeout(this.timer);
    this.target = null;
  }

  isOver(target: T): boolean {
    return this.target === target;
  }
}
