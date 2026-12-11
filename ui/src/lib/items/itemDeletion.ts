// The decisions of the delete dialog (`DeleteItemDialog.svelte`), as
// pure functions: what the reader chose, how that travels to the
// server, and how the server's answer (`ItemDeletion`) is worded.
//
// The dialog asks the server what a deletion with the current choices
// would do and shows the answer; nothing here predicts it. What the
// deletion removes is core's to say.

import type { ItemDeletion } from '$lib/api/generated/ItemDeletion';
import type { TextualMatchKind } from '$lib/api/generated/TextualMatchKind';
import { pluralize } from '$lib/views/format';

/** What the reader decides in the dialog. */
export interface DeletionChoices {
	/** Link fields to delete along: the items pointing here through one. */
	cascade: readonly string[];
	/** Leave references from the remaining items in place, broken. */
	keepReferences: boolean;
}

export const DEFAULT_CHOICES: DeletionChoices = { cascade: [], keepReferences: false };

/** The query string both deletion routes take; empty for the defaults. */
export function deletionQuery(choices: DeletionChoices): string {
	const parameters = new URLSearchParams();
	if (choices.cascade.length > 0) parameters.set('cascade', choices.cascade.join(','));
	if (choices.keepReferences) parameters.set('keep_references', 'true');
	const query = parameters.toString();
	return query === '' ? '' : `?${query}`;
}

/** `choices` with the cascade through `field` switched on or off. */
export function withCascade(
	choices: DeletionChoices,
	field: string,
	enabled: boolean
): DeletionChoices {
	const others = choices.cascade.filter((name) => name !== field);
	return { ...choices, cascade: enabled ? [...others, field] : others };
}

/**
 * The items last seen pointing through each link field while that
 * field was not cascaded. Once the reader cascades through a field its
 * referrers are all deleted and the server no longer lists them; the
 * dialog keeps naming them from here, so the row reads the same under
 * either answer.
 */
export type SeenReferrers = Readonly<Record<string, readonly string[]>>;

/** `seen`, brought up to date with a new answer. */
export function rememberReferrers(
	seen: SeenReferrers,
	deletion: ItemDeletion,
	choices: DeletionChoices
): SeenReferrers {
	// Only a cascaded field keeps what was known; every other field is
	// what the answer says, which is nothing for a field it leaves out.
	const next: Record<string, readonly string[]> = Object.fromEntries(
		Object.entries(seen).filter(([field]) => choices.cascade.includes(field))
	);
	for (const references of deletion.references) {
		if (!choices.cascade.includes(references.field)) {
			next[references.field] = references.referrers;
		}
	}
	return next;
}

/** One link field's row in the dialog. */
export interface CascadeRow {
	field: string;
	/** Whether the reader chose to delete along through this field. */
	cascaded: boolean;
	/** The items pointing through the field, deleted along or not. */
	referrers: readonly string[];
}

/**
 * The rows the dialog shows, in the order of `linkFields` (schema
 * order): every link field somebody points through. A row stays, with
 * the same names, when the reader cascades through its field.
 */
export function cascadeRows(
	linkFields: readonly string[],
	seen: SeenReferrers,
	choices: DeletionChoices
): CascadeRow[] {
	return linkFields.flatMap((field) => {
		const referrers = seen[field] ?? [];
		return referrers.length > 0
			? [{ field, cascaded: choices.cascade.includes(field), referrers }]
			: [];
	});
}

/** Whether any remaining item points at a deleted one. */
export function hasReferences(deletion: ItemDeletion): boolean {
	return deletion.references.length > 0;
}

/**
 * The items deleted along that no row names: what sits below the items
 * the rows list. The rows already name the ones pointing here directly.
 */
export function deletedBelow(deletion: ItemDeletion, rows: readonly CascadeRow[]): string[] {
	const named = new Set(rows.flatMap((row) => (row.cascaded ? row.referrers : [])));
	return deletion.deleted.filter((id) => id !== deletion.id && !named.has(id));
}

/** The confirm button: it carries the number once it is more than one. */
export function confirmLabel(deletion: ItemDeletion | null): string {
	const count = deletion?.deleted.length ?? 1;
	return count === 1 ? 'Delete item' : `Delete ${pluralize(count, 'item')}`;
}

/**
 * Why the deletion cannot go ahead while the timer runs, or `null`.
 * The server refuses the same case; this says so before the click.
 */
export function timerBlock(deletion: ItemDeletion, runningItemId: string | null): string | null {
	if (runningItemId === null || !deletion.deleted.includes(runningItemId)) return null;
	return `The timer is running on '${runningItemId}'. Stop it before deleting the item.`;
}

const MENTION_PLACES: Record<TextualMatchKind, string> = {
	item_body: 'description',
	unparseable_item: 'unreadable item',
	config: 'project config',
	schema: 'schema',
	views: 'views',
	resources: 'resources',
	template: 'template'
};

/** What kind of file a mention sits in, in a word or two. */
export function mentionPlace(kind: TextualMatchKind): string {
	return MENTION_PLACES[kind];
}
