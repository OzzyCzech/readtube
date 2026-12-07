/**
 * Everything that depends on YouTube's current (unofficial) API lives here,
 * so it can be updated in one place when YouTube changes something.
 *
 * Last verified against live YouTube responses: 2026-12-04.
 */

/** Origin of every request ReadTube makes. URLs are always built from a validated video ID. */
export const YOUTUBE_ORIGIN = "https://www.youtube.com";

/** Hostnames accepted in user-supplied video URLs. */
export const YOUTUBE_HOSTS: ReadonlySet<string> = new Set([
	"youtube.com",
	"www.youtube.com",
	"m.youtube.com",
	"music.youtube.com",
	"youtube-nocookie.com",
	"www.youtube-nocookie.com",
]);

/** Hostnames of the short link service. */
export const SHORT_LINK_HOSTS: ReadonlySet<string> = new Set(["youtu.be", "www.youtu.be"]);

/** YouTube video IDs are 11 characters from the URL-safe base64 alphabet. */
export const VIDEO_ID_PATTERN = /^[A-Za-z0-9_-]{11}$/;

export const watchUrl = (videoId: string): string => `${YOUTUBE_ORIGIN}/watch?v=${videoId}`;

export const playerUrl = (apiKey: string): string =>
	`${YOUTUBE_ORIGIN}/youtubei/v1/player?key=${encodeURIComponent(apiKey)}&prettyPrint=false`;

/**
 * InnerTube client used for the player request. The ANDROID client still returns
 * caption URLs that work without a PO token; the WEB client marks them with `exp=xpe`.
 */
export const INNERTUBE_CLIENT = {
	clientName: "ANDROID",
	clientVersion: "20.10.38",
	hl: "en",
} as const;

/** Headers sent with every request. English responses keep error detection stable. */
export const DEFAULT_HEADERS: Readonly<Record<string, string>> = {
	"Accept-Language": "en-US,en;q=0.9",
	"User-Agent":
		"Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
};

/** Path of the timed text endpoint that serves caption tracks. */
export const TIMEDTEXT_PATH = "/api/timedtext";

/** Caption format requested from the timed text endpoint. XML is parsed as a fallback. */
export const CAPTION_FORMAT = "json3";

export const API_KEY_PATTERN = /"INNERTUBE_API_KEY":\s*"([A-Za-z0-9_-]+)"/;

/** The consent wall shown in some regions posts to this exact form action. */
export const CONSENT_FORM_MARKER = 'action="https://consent.youtube.com/s"';
export const CONSENT_VALUE_PATTERN = /name="v" value="([^"]*)"/;

export const RECAPTCHA_MARKER = 'class="g-recaptcha"';

/** Caption URLs carrying `exp=xpe` only work with a PO token. */
export const PO_TOKEN_PARAM = { name: "exp", value: "xpe" } as const;

/** Default time limit for a whole operation, in milliseconds. */
export const DEFAULT_TIMEOUT_MS = 30_000;

/** Retries for transient failures (network errors and HTTP 5xx). HTTP 429 is never retried. */
export const DEFAULT_RETRIES = 2;
export const RETRY_DELAY_MS = 500;
