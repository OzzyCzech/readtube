import { ReadTubeError } from "../errors.js";
import { SHORT_LINK_HOSTS, VIDEO_ID_PATTERN, YOUTUBE_HOSTS } from "./config.js";

/** URL path prefixes that are followed by the video ID. */
const ID_PATH_PREFIXES = ["shorts", "embed", "live", "v", "e"];

/**
 * Extracts the video ID from a YouTube URL or validates a bare video ID.
 *
 * Accepts watch, `youtu.be`, Shorts, embed and live URLs, with or without a scheme
 * and with any extra query parameters. Only YouTube hostnames are accepted.
 *
 * @throws {ReadTubeError} `INVALID_VIDEO_ID` when no valid ID can be extracted.
 */
export function parseVideoId(input: string): string {
	const value = String(input ?? "").trim();
	if (VIDEO_ID_PATTERN.test(value)) return value;

	const id = idFromUrl(value);
	if (id !== undefined && VIDEO_ID_PATTERN.test(id)) return id;

	throw new ReadTubeError(
		"INVALID_VIDEO_ID",
		value === ""
			? "No video URL or ID was provided."
			: `"${truncate(value)}" is not a YouTube video ID or a supported YouTube URL.`,
	);
}

function idFromUrl(value: string): string | undefined {
	if (value === "" || /\s/.test(value)) return undefined;

	const withScheme = /^[a-z][a-z0-9+.-]*:\/\//i.test(value) ? value : `https://${value}`;
	let url: URL;
	try {
		url = new URL(withScheme);
	} catch {
		return undefined;
	}

	if (url.protocol !== "https:" && url.protocol !== "http:") return undefined;
	if (url.username !== "" || url.password !== "" || url.port !== "") return undefined;

	const host = url.hostname.toLowerCase();
	const segments = url.pathname.split("/").filter(Boolean);

	if (SHORT_LINK_HOSTS.has(host)) return segments[0];
	if (!YOUTUBE_HOSTS.has(host)) return undefined;

	if (segments[0] === "watch") return url.searchParams.get("v") ?? segments[1];
	if (segments.length >= 2 && ID_PATH_PREFIXES.includes(segments[0] ?? "")) return segments[1];
	return undefined;
}

function truncate(value: string, max = 80): string {
	return value.length > max ? `${value.slice(0, max)}…` : value;
}
