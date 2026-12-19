# retrossil

Run newer [Amber](https://amber-lang.com) code on older Amber compilers.

retrossil does for Amber what Babel and core-js do for JavaScript.
Give it the Amber version you have, and it rewrites newer syntax into syntax that version accepts.
It also points imports of standard library functions that version lacks at backported copies.

Under construction. Nothing is usable yet.

## License

[LGPL-3.0](LICENSE.md), the same as Amber, because the backports are taken from Amber's standard
library.
