# xwasser

XWasser for Rust and Python.

> Experimental: pre-1.0, the API can change.

XWasser is the German public-sector (XÖV) standard for drinking-water test reports. Laboratories and
water suppliers send them to the health office through the platform SHAPTH. Most German states
have made it mandatory, several of them for samples taken from 1 January 2027.

The goal:

- Test reports as typed values, read and written without losing anything.
- A check before sending: what the platform would reject, and which result exceeds a limit of the
  drinking water ordinance (TrinkwV), each with its source.
- Code lists with their versions, and the way from the old TEIS and Octoware codes to the new ones.

This release reserves the name; it holds none of this yet.

An independent project, not affiliated with the publishers of XWasser or the operators of SHAPTH.

Dual-licensed under MIT or Apache-2.0.
