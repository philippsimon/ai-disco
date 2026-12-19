# Design

The input callback only keeps the peak sample (atomic f32 bits). The
engine control loop reads and resets it ten times a second and feeds a
`VoiceGate` (threshold, hold time). `update_duck` ducks to the lower of
the MC level and the microphone level while either is active and sets the
calm light level; the mixer glides the duck gain within 0.4 s. In
push-to-talk mode no input stream is opened, so no microphone permission
is needed.
