// The view form's working copy of a view's `display:` block: how the
// persisted block becomes form state, and how the form state becomes the
// block that is saved.
//
// A role left on "default" is absent from `views.yaml`, so it inherits
// from `defaults.display` in `config.yaml` and then the per-kind
// fallback. The form never writes a role the user did not set.
//
// `fields` has a third state besides "unset" and "these fields": an
// explicit empty list, the documented "show no fields". The form has no
// control for it, so a view that carries it keeps it for as long as no
// field is picked — an edit of something else must not turn a quiet
// card into one that shows every field.

import { isRecord } from './viewKinds';

/**
 * The `color` role's value for "no tint", as `views.yaml` spells it.
 * Core owns the spelling (`COLOR_NONE_SENTINEL` in
 * `crates/core/src/model/views.rs`) and reserves it as a field name;
 * this is the form's copy of that one word.
 */
export const COLOR_NONE = 'none';

/** The roles as the form edits them; `''` and `[]` mean "default". */
export interface DisplayDraft {
	title: string;
	subtitle: string;
	color: string;
	fields: string[];
}

export interface DisplaySeed {
	draft: DisplayDraft;
	/** The persisted block says `fields: []`: keep it while none is picked. */
	keepEmptyFields: boolean;
}

function text(value: unknown): string {
	return typeof value === 'string' ? value : '';
}

/**
 * Read a persisted `display:` block (or its absence) into form state.
 * The block has exactly these four roles: core refuses any other key,
 * reading and writing, so there is nothing else to carry.
 */
export function seedDisplay(display: unknown): DisplaySeed {
	const record = isRecord(display) ? display : {};
	const { title, subtitle, color, fields } = record;
	const names = Array.isArray(fields)
		? fields.filter((name): name is string => typeof name === 'string')
		: [];
	return {
		draft: { title: text(title), subtitle: text(subtitle), color: text(color), fields: names },
		keepEmptyFields: Array.isArray(fields) && fields.length === 0
	};
}

/**
 * The `display:` block to save, or `undefined` when nothing is set and
 * the key is left out of the view altogether.
 */
export function displayPayload(
	draft: DisplayDraft,
	keepEmptyFields: boolean
): Record<string, unknown> | undefined {
	const display: Record<string, unknown> = {};
	if (draft.title !== '') display.title = draft.title;
	if (draft.subtitle !== '') display.subtitle = draft.subtitle;
	if (draft.color !== '') display.color = draft.color;
	if (draft.fields.length > 0) display.fields = draft.fields;
	else if (keepEmptyFields) display.fields = [];
	return Object.keys(display).length > 0 ? display : undefined;
}

/**
 * What a text role or `fields` can name: the virtual `id` first, then
 * every schema field. A schema may declare `id` itself (to describe
 * it); it is still offered once.
 */
export function textRoleCandidates(fieldNames: readonly string[]): string[] {
	return ['id', ...fieldNames.filter((name) => name !== 'id')];
}

/**
 * The names a role's picker offers: `candidates` in order, with the
 * current value appended when it is not among them — a role that names
 * a field the schema no longer has must stay visible to be fixed, not
 * read as "default".
 */
export function roleOptions(candidates: readonly string[], current: string): string[] {
	if (current === '' || candidates.includes(current)) return [...candidates];
	return [...candidates, current];
}
