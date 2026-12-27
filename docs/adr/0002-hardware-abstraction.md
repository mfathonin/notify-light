# ADR 0002: Hardware abstraction

Accepted direction: backend interface declares hardware capabilities and consumes frames; renderer maps logical progress to physical LED positions. Prototype targets a 15-LED ring and OpenRGB. Later support WLED and generic layouts. SDK clients require OpenRGB hardware server; do not confuse them with direct HID drivers. Do not copy driver code without license review.
