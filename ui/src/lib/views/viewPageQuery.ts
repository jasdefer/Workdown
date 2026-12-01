// The query string of a view page (`/views/:id?…`): which parameters
// it has, and how one of them is changed while the others are kept.
//
//   ?item=task-1   the item whose detail is open
//   ?pick=ben      the quick filter's pick: the items holding that value
//   ?pick=         … the items without a value
//   ?pick-all      … no narrowing
//
// Each parameter has its own reader (the item's detail, the quick
// filter), and every change to one of them goes through here, so a
// link that opens an item cannot drop the pick and a pick cannot close
// the item. A further parameter is added here, once, not at each
// place that builds a link.
//
// "All" needs a spelling of its own because a query that names no pick
// already means something else: what this browser remembers for the
// view (`quickFilter.ts`).

import type { QuickFilterPick } from '$lib/api/generated/QuickFilterPick';
import { ALL, NO_VALUE, valuePick } from './quickFilter';

const ITEM_PARAM = 'item';
const PICK_PARAM = 'pick';
const ALL_PARAM = 'pick-all';

// `URLSearchParams` would spell the bare flag `pick-all=`.
function toSearch(params: URLSearchParams): string {
	const all = params.has(ALL_PARAM);
	params.delete(ALL_PARAM);
	const rest = params.toString();
	const parts = [...(all ? [ALL_PARAM] : []), ...(rest === '' ? [] : [rest])];
	return parts.length === 0 ? '' : `?${parts.join('&')}`;
}

// ── The open item ───────────────────────────────────────────────────

/** The id of the item whose detail the query opens, or `null`. */
export function openItemOf(params: URLSearchParams): string | null {
	return params.get(ITEM_PARAM);
}

/** `search` with that item open and everything else kept. */
export function withItem(search: string, itemId: string): string {
	const params = new URLSearchParams(search);
	params.set(ITEM_PARAM, itemId);
	return toSearch(params);
}

/** `search` with no item open and everything else kept; `''` when nothing is left. */
export function withoutItem(search: string): string {
	const params = new URLSearchParams(search);
	params.delete(ITEM_PARAM);
	return toSearch(params);
}

// ── The quick filter's pick ─────────────────────────────────────────

/**
 * The pick the query names, or `null` when it names none. Reads the
 * two parameters by name only, so a SvelteKit `load` calling this
 * re-runs for them and for nothing else in the query.
 */
export function pickOf(params: URLSearchParams): QuickFilterPick | null {
	if (params.has(ALL_PARAM)) return ALL;
	const value = params.get(PICK_PARAM);
	if (value === null) return null;
	return value === '' ? NO_VALUE : valuePick(value);
}

/** `search` with the pick written into it and everything else kept. */
export function withPick(search: string, pick: QuickFilterPick): string {
	const params = new URLSearchParams(search);
	params.delete(PICK_PARAM);
	params.delete(ALL_PARAM);
	const rest = params.toString();
	// Written by hand so the pick reads at the front of the query.
	const own =
		pick.kind === 'all'
			? ALL_PARAM
			: `${PICK_PARAM}=${pick.kind === 'value' ? encodeURIComponent(pick.value) : ''}`;
	return `?${own}${rest === '' ? '' : `&${rest}`}`;
}
