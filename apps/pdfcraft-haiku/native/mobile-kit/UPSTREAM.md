# air/OS Mobile Kit

`MobileKit.h` is Mobile Kit version 3 from the air/OS Haiku fork (MIT license),
header-only. The copy lets PdfCraft build with Haiku sysroots that predate
Mobile Kit; air/OS SDKs ship the same header. `../mobile.h` is what the host
uses from it (the same file is in each Craft's host).

[Upstream header at 1b43406](https://github.com/airos-works/haiku/blob/1b434062978aed74ffa79a062faaf4d28b8966b5/headers/os/MobileKit.h)

Local change: `Detail::ThreadSkin()` keeps the skin style in a Haiku TLS slot
(`tls_allocate()`, `tls_address()`) instead of a `static thread_local`. Haiku
has no static TLS block, so in an executable linked as a PIE (rustc's links)
ld turns the thread_local's access into an `%fs`-relative one that reads and
writes outside the thread's TLS slots, or into an `R_X86_64_TPOFF64`
relocation that runtime_loader refuses ("Troubles relocating: Bad data").
The Haiku tree has the same fix as fd6760ec84 (on the `mobile-views` branch,
on its way to master): drop this note when the header is next updated from
upstream.
