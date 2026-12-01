// The reader's pick in a view's quick filter: what a pick is, how it is
// sent to the server, and how this browser remembers it per view.
//
// Where the pick lives in the page's address is `viewPageQuery.ts`,
// which owns the view page's whole query string. A page that names no
// pick there shows what this browser last picked for the view, so Anna
// gets her board from the navigation without workdown knowing who she
// is.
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

export function valuePick(value: string): QuickFilterPick {
	return { kind: 'value', value };
}

export function samePick(left: QuickFilterPick, right: QuickFilterPick): boolean {
	if (left.kind === 'value' && right.kind === 'value') return left.value === right.value;
	return left.kind === right.kind;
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
 * The pick a view page asks the server for: what its address says
 * (`fromAddress`, `null` when it names no pick), else what this browser
 * remembers, else everything. `remembered` tells the caller the pick
 * came from memory, so it can forget one the server no longer offers.
 */
export function pickForPage(
	fromAddress: QuickFilterPick | null,
	viewId: string
): { pick: QuickFilterPick; remembered: boolean } {
	if (fromAddress !== null) return { pick: fromAddress, remembered: false };
	const fromMemory = loadPick(viewId);
	if (fromMemory !== null) return { pick: fromMemory, remembered: true };
	return { pick: ALL, remembered: false };
}
