# Design: Phone pages that survive party Wi-Fi

- **Back-off** 1, 2, 4, 8 s, then every 15 s; `online` and
  `visibilitychange` reset it and reconnect at once (phones suspend
  background pages, so the socket is often dead when the page returns).
- **Last state in localStorage**, written on every live message. Nothing
  secret is stored beyond what the page already shows.
- **Service worker** only registers in a secure context. A LAN address over
  plain http is not one, so on most phones the cache only works when the
  page is opened via https or localhost; the reconnect logic does not depend
  on it. Network first, so new app versions show at once.
- **mDNS** via `mdns-sd`: one `_http._tcp` service with host `ai-disco.local`
  and the LAN IP. Failure is logged and ignored; the IP address stays the
  primary QR target because Android resolves `.local` names unreliably.
- **Guest QR on screens** is computed per request from the Host header port
  and the LAN IP, because screens on the DJ's computer use `localhost`.
