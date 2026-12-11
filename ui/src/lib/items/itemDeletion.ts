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

/** One link field's row in the dialog. */
export interface CascadeRow {
	field: string;
	/** Whether the reader chose to delete along through this field. */
	cascaded: boolean;
	/** The items pointing through the field that stay. */
	remaining: readonly string[];
	/** The ones deleted along, through this field or another. */
	deleted: readonly string[];
}

/**
 * The rows the dialog shows: every link field somebody points through,
 * in the answer's order (schema order). The answer lists an item under
 * its field whether it stays or is deleted along, so a row and its
 * names stay when the reader cascades through the field.
 */
export function cascadeRows(deletion: ItemDeletion, choices: DeletionChoices): CascadeRow[] {
	return deletion.references.map((references) => ({
		field: references.field,
		cascaded: choices.cascade.includes(references.field),
		remaining: references.remaining,
		deleted: references.deleted
	}));
}

/** Whether any remaining item points at a deleted one. */
export function hasReferences(deletion: ItemDeletion): boolean {
	return deletion.references.some((references) => references.remaining.length > 0);
}

/** The confirm button: it carries the number once it is more than one. */
export function confirmLabel(deletion: ItemDeletion | null): string {
	const count = deletion?.deleted.length ?? 1;
	return count === 1 ? 'Delete item' : `Delete ${pluralize(count, 'item')}`;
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
