// YouTube links (#183): same rules as parse_video_id in
// crates/engine/src/youtube.rs, to give feedback before asking the engine.
export function looksLikeYouTube(s: string): boolean {
  const v = s.trim()
  return /^[A-Za-z0-9_-]{11}$/.test(v) || /(^|\/\/|\.|^)(youtube\.com|youtu\.be|youtube-nocookie\.com)\//i.test(v)
}
