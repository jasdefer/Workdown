// The reader's pick in a view's quick filter: where it lives in the
// page's URL, and how this browser remembers it per view.
//
// The URL carries the pick so "Ben's board" is a link:
//
//   ?pick=ben    the items holding that value
//   ?pick=       the items without a value
//   ?pick-all    no narrowing
//   (neither)    nothing said — the remembered pick applies
//
// "All" needs a spelling of its own because saying nothing already
// means something else: opening a view from the navigation lands on
// what this browser last picked there, so Anna gets her board without
// workdown knowing who she is.
//
// The remembered pick is kept the way every per-browser choice is
// (`items/itemPlacement.ts`): a pure load/save pair, a
// `workdown.`-prefixed key, a read that falls back instead of
// throwing. Only the reader's own click is remembered; following
// somebody's link shows their pick and leaves this one alone.

import type { QuickFilterPick } from '$lib/api/generated/QuickFilterPick';

export const ALL: QuickFilterPick = { kind: 'all' };
export const NO_VALUE: QuickFilterPick = { kind: 'no_value' };

/** Up to this many values are chips; more become a dropdown. */
export const CHIP_LIMIT = 6;

const PICK_PARAM = 'pick';
const ALL_PARAM = 'pick-all';

export function valuePick(value: string): QuickFilterPick {
	return { kind: 'value', value };
}

export function samePick(left: QuickFilterPick, right: QuickFilterPick): boolean {
	if (left.kind === 'value' && right.kind === 'value') return left.value === right.value;
	return left.kind === right.kind;
}

// ── URL ─────────────────────────────────────────────────────────────

/**
 * The pick a page URL names, or `null` when it names none. Reads the
 * two parameters by name only, so a SvelteKit `load` calling this
 * re-runs for them and for nothing else in the query.
 */
export function pickFromUrl(params: URLSearchParams): QuickFilterPick | null {
	if (params.has(ALL_PARAM)) return ALL;
	const value = params.get(PICK_PARAM);
	if (value === null) return null;
	return value === '' ? NO_VALUE : valuePick(value);
}

/** `search` with the pick written into it and everything else kept. */
export function searchWithPick(search: string, pick: QuickFilterPick): string {
	const params = new URLSearchParams(search);
	params.delete(PICK_PARAM);
	params.delete(ALL_PARAM);
	const rest = params.toString();
	// Written by hand: `URLSearchParams` would spell the bare flag
	// `pick-all=`, and the pick reads best at the front of the query.
	const own =
		pick.kind === 'all'
			? ALL_PARAM
			: `${PICK_PARAM}=${pick.kind === 'value' ? encodeURIComponent(pick.value) : ''}`;
	return `?${own}${rest === '' ? '' : `&${rest}`}`;
}

/**
 * The `pick` parameter of the view request: the value, `''` for "no
 * value", `undefined` (no parameter) for "all".
 */
export function pickRequestParam(pick: QuickFilterPick): string | undefined {
	if (pick.kind === 'value') return pick.value;
	return pick.kind === 'no_value' ? '' : undefined;
}

// ── Browser memory ──────────────────────────────────────────────────

function storageKey(viewId: string): string {
	return `workdown.quickFilter.${viewId}`;
}

function asPick(parsed: unknown): QuickFilterPick | null {
	if (typeof parsed !== 'object' || parsed === null) return null;
	const candidate = parsed as Record<string, unknown>;
	if (candidate.kind === 'all') return ALL;
	if (candidate.kind === 'no_value') return NO_VALUE;
	if (candidate.kind === 'value' && typeof candidate.value === 'string') {
		return valuePick(candidate.value);
	}
	return null;
}

/** The pick this browser remembers for the view, or `null` for none. */
export function loadPick(viewId: string): QuickFilterPick | null {
	if (typeof localStorage === 'undefined') return null;
	try {
		const raw = localStorage.getItem(storageKey(viewId));
		return raw === null ? null : asPick(JSON.parse(raw));
	} catch {
		return null;
	}
}

/** Remember a pick for the view, or forget it with `null`. */
export function savePick(viewId: string, pick: QuickFilterPick | null): void {
	if (typeof localStorage === 'undefined') return;
	try {
		if (pick === null) localStorage.removeItem(storageKey(viewId));
		else localStorage.setItem(storageKey(viewId), JSON.stringify(pick));
	} catch {
		// A blocked store only loses the memory, not the pick itself.
	}
}

/**
 * The pick a view page asks the server for: what the URL says, else
 * what this browser remembers, else everything. `remembered` tells the
 * caller the pick came from memory, so it can forget one the server
 * no longer offers.
 */
export function pickForPage(
	params: URLSearchParams,
	viewId: string
): { pick: QuickFilterPick; remembered: boolean } {
	const fromUrl = pickFromUrl(params);
	if (fromUrl !== null) return { pick: fromUrl, remembered: false };
	const fromMemory = loadPick(viewId);
	if (fromMemory !== null) return { pick: fromMemory, remembered: true };
	return { pick: ALL, remembered: false };
}
