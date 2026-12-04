// vitest-axe 0.1 augments the legacy `Vi` namespace; register its matcher with current Vitest.
import "vitest";

declare module "vitest" {
  interface Assertion {
    toHaveNoViolations(): void;
  }
  interface AsymmetricMatchersContaining {
    toHaveNoViolations(): void;
  }
}
