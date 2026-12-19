# Design

- The timeline (phases, auto switch, last plan as track ids per phase) is
  stored in the settings, so it survives a restart and can go into event
  templates later.
- One structured-output call (`EveningAnswer`: title, summary, songs per
  phase) uses the shared DJ system prompt and the cached catalogue. Fixed
  songs are given by catalogue number and put first in their phase by the
  engine; songs used earlier in the evening are dropped.
- The engine has no time-zone database, so the desktop UI passes the local
  time (minutes after midnight) every 20 s. `due_phase` treats times before
  the first phase's start as after midnight, so 18:00-02:00 evenings work.
- Auto switch only moves forward, only when the playing song belongs to an
  earlier phase of the plan, and never during a running switch.
