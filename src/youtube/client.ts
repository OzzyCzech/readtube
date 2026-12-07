import { ReadTubeError, type ReadTubeErrorCode } from "../errors.js";
import type { RequestOptions, VideoMetadata } from "../types.js";
import { parseChapters } from "./chapters.js";
import {
	API_KEY_PATTERN,
	CONSENT_FORM_MARKER,
	CONSENT_VALUE_PATTERN,
	DEFAULT_HEADERS,
	DEFAULT_RETRIES,
	DEFAULT_TIMEOUT_MS,
	INNERTUBE_CLIENT,
	playerUrl,
	RECAPTCHA_MARKER,
	RETRY_DELAY_MS,
	watchUrl,
} from "./config.js";

/** Raw InnerTube player response. Only the parts ReadTube reads are typed. */
export interface PlayerResponse {
	playabilityStatus?: PlayabilityStatus;
	videoDetails?: Record<string, unknown>;
	captions?: { playerCaptionsTracklistRenderer?: unknown };
	streamingData?: unknown;
	[key: string]: unknown;
}

interface PlayabilityStatus {
	status?: string;
	reason?: string;
	errorScreen?: unknown;
}

/** State shared by the requests of one operation (one video). */
export interface Session {
	videoId: string;
	fetch: typeof globalThis.fetch;
	signal: AbortSignal;
	retries: number;
	cookies: Map<string, string>;
	timeoutSignal: AbortSignal;
	userSignal?: AbortSignal;
	timeout: number;
}

export function createSession(videoId: string, options: RequestOptions = {}): Session {
	const timeout = options.timeout ?? DEFAULT_TIMEOUT_MS;
	const timeoutSignal = AbortSignal.timeout(timeout);
	const signals = options.signal ? [options.signal, timeoutSignal] : [timeoutSignal];
	const fetchImpl = options.fetch ?? globalThis.fetch;
	if (typeof fetchImpl !== "function") {
		throw new TypeError("No fetch implementation available. Pass one via options.fetch.");
	}
	const session: Session = {
		videoId,
		fetch: fetchImpl,
		signal: AbortSignal.any(signals),
		retries: Math.max(0, options.retries ?? DEFAULT_RETRIES),
		cookies: new Map(),
		timeoutSignal,
		timeout,
	};
	if (options.signal) session.userSignal = options.signal;
	return session;
}

/** Loads the watch page and the InnerTube player response for the session's video. */
export async function fetchPlayerResponse(session: Session): Promise<PlayerResponse> {
	const html = await fetchWatchPage(session);
	const apiKey = extractApiKey(html, session.videoId);

	const response = await request(session, playerUrl(apiKey), {
		method: "POST",
		headers: { "Content-Type": "application/json" },
		body: JSON.stringify({ context: { client: INNERTUBE_CLIENT }, videoId: session.videoId }),
	});
	assertOk(response, session.videoId);
	const body = await readText(session, response);
	return parsePlayerResponse(body, session.videoId);
}

/** Downloads a caption track from an already validated timed text URL. */
export async function fetchCaptionData(
	session: Session,
	url: string,
	translated: boolean,
): Promise<string> {
	const response = await request(session, url);
	if (response.status === 429 && translated) {
		throw new ReadTubeError(
			"TRANSLATION_NOT_AVAILABLE",
			"YouTube refused the machine-translated captions (HTTP 429). YouTube currently blocks " +
				"anonymous requests for auto-translated captions even when the original track " +
				"downloads fine. Request the original language instead.",
			{ videoId: session.videoId, status: 429 },
		);
	}
	assertOk(response, session.videoId);
	const body = await readText(session, response);
	if (body.trim() === "") throw poTokenError(session.videoId);
	return body;
}

export function extractApiKey(html: string, videoId: string): string {
	const match = API_KEY_PATTERN.exec(html);
	if (match?.[1]) return match[1];
	if (html.includes(RECAPTCHA_MARKER))
		throw ipBlockedError(videoId, "YouTube asked for a CAPTCHA.");
	throw new ReadTubeError(
		"API_CHANGED",
		"Could not find the InnerTube API key on the YouTube watch page. YouTube may have changed its page structure.",
		{ videoId },
	);
}

export function parsePlayerResponse(body: string, videoId: string): PlayerResponse {
	if (body.trim() === "") {
		throw new ReadTubeError("INVALID_RESPONSE", "YouTube returned an empty player response.", {
			videoId,
		});
	}
	let data: unknown;
	try {
		data = JSON.parse(body);
	} catch (cause) {
		throw new ReadTubeError(
			"INVALID_RESPONSE",
			"YouTube returned a player response that is not valid JSON.",
			{
				videoId,
				cause,
			},
		);
	}
	if (!isRecord(data)) {
		throw new ReadTubeError("INVALID_RESPONSE", "YouTube returned an unexpected player response.", {
			videoId,
		});
	}
	if (!isRecord(data.playabilityStatus) && !isRecord(data.videoDetails)) {
		throw new ReadTubeError(
			"API_CHANGED",
			"The player response has neither playability status nor video details. YouTube may have changed its API.",
			{ videoId },
		);
	}
	return data as PlayerResponse;
}

/** Throws a specific error when YouTube reports that the video cannot be played. */
export function assertPlayable(player: PlayerResponse, videoId: string): void {
	const playability = isRecord(player.playabilityStatus) ? player.playabilityStatus : {};
	const status = typeof playability.status === "string" ? playability.status : undefined;
	if (status === undefined || status === "OK") return;

	const reason = typeof playability.reason === "string" ? playability.reason : "";
	const details = [reason, ...subreasons(playability.errorScreen)].filter(Boolean).join(" ");

	if (/not a bot/i.test(reason)) throw ipBlockedError(videoId, `YouTube responded: "${reason}".`);
	if (
		status === "AGE_CHECK_REQUIRED" ||
		status === "AGE_VERIFICATION_REQUIRED" ||
		/inappropriate for some users|confirm your age|age-restricted/i.test(reason)
	) {
		throw new ReadTubeError(
			"AGE_RESTRICTED",
			"This video is age-restricted. YouTube only serves it to signed-in users, and ReadTube does not sign in.",
			{ videoId },
		);
	}
	throw new ReadTubeError(
		"VIDEO_UNAVAILABLE",
		details
			? `The video is unavailable: ${details}`
			: `The video is unavailable (status ${status}).`,
		{ videoId },
	);
}

export function extractMetadata(videoId: string, player: PlayerResponse): VideoMetadata {
	const metadata: VideoMetadata = { id: videoId, url: watchUrl(videoId) };
	const details = player.videoDetails;
	if (!isRecord(details)) return metadata;

	const title = nonEmptyString(details.title);
	const author = nonEmptyString(details.author);
	const channelId = nonEmptyString(details.channelId);
	const description = nonEmptyString(details.shortDescription);
	const duration = Number(details.lengthSeconds);
	const thumbnail = largestThumbnail(details.thumbnail);

	if (title !== undefined) metadata.title = title;
	if (author !== undefined) metadata.author = author;
	if (channelId !== undefined) metadata.channelId = channelId;
	if (typeof details.lengthSeconds === "string" && Number.isFinite(duration) && duration > 0) {
		metadata.duration = duration;
	}
	if (thumbnail !== undefined) metadata.thumbnail = thumbnail;
	if (description !== undefined) {
		metadata.description = description;
		const chapters = parseChapters(description, metadata.duration);
		if (chapters !== undefined) metadata.chapters = chapters;
	}
	return metadata;
}

async function fetchWatchPage(session: Session): Promise<string> {
	const url = watchUrl(session.videoId);
	let html = await getText(session, url);
	if (!html.includes(CONSENT_FORM_MARKER)) return html;

	const consent = CONSENT_VALUE_PATTERN.exec(html)?.[1];
	if (consent === undefined) throw consentError(session.videoId);
	session.cookies.set("CONSENT", `YES+${consent}`);
	html = await getText(session, url);
	if (html.includes(CONSENT_FORM_MARKER)) throw consentError(session.videoId);
	return html;
}

async function getText(session: Session, url: string): Promise<string> {
	const response = await request(session, url);
	assertOk(response, session.videoId);
	return readText(session, response);
}

/**
 * Performs one HTTP request with the session's headers, cookies and signal.
 * Network errors and HTTP 5xx responses are retried a bounded number of times;
 * every other response is returned to the caller.
 */
async function request(session: Session, url: string, init: RequestInit = {}): Promise<Response> {
	for (let attempt = 0; ; attempt++) {
		throwIfAborted(session);
		const headers = new Headers(DEFAULT_HEADERS);
		for (const [name, value] of new Headers(init.headers)) headers.set(name, value);
		if (session.cookies.size > 0) {
			headers.set("Cookie", [...session.cookies].map(([k, v]) => `${k}=${v}`).join("; "));
		}

		let response: Response;
		try {
			response = await session.fetch(url, { ...init, headers, signal: session.signal });
		} catch (cause) {
			throwIfAborted(session, cause);
			if (attempt < session.retries) {
				await sleep(session, RETRY_DELAY_MS * 2 ** attempt);
				continue;
			}
			throw new ReadTubeError("NETWORK_ERROR", `Request to YouTube failed: ${describe(cause)}`, {
				videoId: session.videoId,
				cause,
			});
		}

		storeCookies(session, response);
		if (response.status >= 500 && attempt < session.retries) {
			await response.body?.cancel().catch(() => {});
			await sleep(session, RETRY_DELAY_MS * 2 ** attempt);
			continue;
		}
		return response;
	}
}

async function readText(session: Session, response: Response): Promise<string> {
	try {
		return await response.text();
	} catch (cause) {
		throwIfAborted(session, cause);
		throw new ReadTubeError(
			"NETWORK_ERROR",
			`Reading the YouTube response failed: ${describe(cause)}`,
			{
				videoId: session.videoId,
				cause,
			},
		);
	}
}

function assertOk(response: Response, videoId: string): void {
	if (response.ok) return;
	if (response.status === 429) {
		const retryAfter = parseRetryAfter(response.headers.get("Retry-After"));
		throw new ReadTubeError(
			"RATE_LIMITED",
			"YouTube is rate limiting requests from this IP address (HTTP 429). Wait before trying again" +
				(retryAfter === undefined ? "." : ` (Retry-After: ${retryAfter} s).`),
			{ videoId, status: 429, ...(retryAfter === undefined ? {} : { retryAfter }) },
		);
	}
	throw new ReadTubeError("NETWORK_ERROR", `YouTube responded with HTTP ${response.status}.`, {
		videoId,
		status: response.status,
	});
}

function storeCookies(session: Session, response: Response): void {
	const headers = response.headers as Headers & { getSetCookie?: () => string[] };
	const cookies = typeof headers.getSetCookie === "function" ? headers.getSetCookie() : [];
	for (const cookie of cookies) {
		const pair = cookie.split(";", 1)[0] ?? "";
		const separator = pair.indexOf("=");
		if (separator > 0)
			session.cookies.set(pair.slice(0, separator).trim(), pair.slice(separator + 1).trim());
	}
}

function throwIfAborted(session: Session, cause?: unknown): void {
	if (session.userSignal?.aborted) {
		throw new ReadTubeError("ABORTED", "The operation was aborted.", {
			videoId: session.videoId,
			cause: cause ?? session.userSignal.reason,
		});
	}
	if (session.timeoutSignal.aborted) {
		throw new ReadTubeError("TIMEOUT", `The operation timed out after ${session.timeout} ms.`, {
			videoId: session.videoId,
			cause: cause ?? session.timeoutSignal.reason,
		});
	}
}

function sleep(session: Session, ms: number): Promise<void> {
	return new Promise((resolve, reject) => {
		const onAbort = () => {
			clearTimeout(timer);
			try {
				throwIfAborted(session);
			} catch (error) {
				reject(error);
			}
		};
		const timer = setTimeout(() => {
			session.signal.removeEventListener("abort", onAbort);
			resolve();
		}, ms);
		session.signal.addEventListener("abort", onAbort, { once: true });
	});
}

function parseRetryAfter(value: string | null): number | undefined {
	if (value === null) return undefined;
	const seconds = Number(value);
	if (Number.isFinite(seconds) && seconds >= 0) return seconds;
	const date = Date.parse(value);
	return Number.isNaN(date) ? undefined : Math.max(0, Math.ceil((date - Date.now()) / 1000));
}

function subreasons(errorScreen: unknown): string[] {
	const renderer = isRecord(errorScreen) ? errorScreen.playerErrorMessageRenderer : undefined;
	const subreason = isRecord(renderer) ? renderer.subreason : undefined;
	return isRecord(subreason) ? textOf(subreason).split("\n").filter(Boolean) : [];
}

/** Reads YouTube's `{ simpleText }` or `{ runs: [{ text }] }` text objects. */
export function textOf(value: unknown): string {
	if (!isRecord(value)) return "";
	if (typeof value.simpleText === "string") return value.simpleText;
	if (Array.isArray(value.runs)) {
		return value.runs
			.map((run) => (isRecord(run) && typeof run.text === "string" ? run.text : ""))
			.join("");
	}
	return "";
}

function largestThumbnail(value: unknown): string | undefined {
	const list = isRecord(value) && Array.isArray(value.thumbnails) ? value.thumbnails : [];
	let best: { url: string; width: number } | undefined;
	for (const item of list) {
		if (!isRecord(item) || typeof item.url !== "string") continue;
		const width = typeof item.width === "number" ? item.width : 0;
		if (best === undefined || width >= best.width) best = { url: item.url, width };
	}
	return best?.url;
}

function ipBlockedError(videoId: string, detail: string): ReadTubeError {
	return error(
		"IP_BLOCKED",
		`YouTube is blocking requests from this IP address. ${detail} This is common for cloud ` +
			"and datacenter IPs or after many requests. Try again later or from another network; " +
			"ReadTube does not bypass YouTube's bot protection.",
		videoId,
	);
}

function consentError(videoId: string): ReadTubeError {
	return error(
		"CONSENT_REQUIRED",
		"YouTube showed a cookie consent page that ReadTube could not accept automatically.",
		videoId,
	);
}

export function poTokenError(videoId: string): ReadTubeError {
	return error(
		"PO_TOKEN_REQUIRED",
		"YouTube only serves this caption track with a Proof of Origin (PO) token, which ReadTube " +
			"does not generate. YouTube's API may have changed; check for a newer ReadTube version.",
		videoId,
	);
}

function error(code: ReadTubeErrorCode, message: string, videoId: string): ReadTubeError {
	return new ReadTubeError(code, message, { videoId });
}

function describe(cause: unknown): string {
	return cause instanceof Error ? cause.message : String(cause);
}

function nonEmptyString(value: unknown): string | undefined {
	return typeof value === "string" && value.trim() !== "" ? value : undefined;
}

export function isRecord(value: unknown): value is Record<string, unknown> {
	return typeof value === "object" && value !== null && !Array.isArray(value);
}
