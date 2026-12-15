# Project Rules

- Keep code clean, simple, and flat. Do not overcomplicate or overengineer.
- Write as few comments as possible. Prefer clear names and structure; only comment genuinely non-obvious workarounds or invariants.
- Keep tests in separate files under `tests/` — never place inline `#[cfg(test)]` modules inside `src/`.
- Keep platform-specific logic isolated in `src/platform/` and keep annotations/tools straightforward to extend.
