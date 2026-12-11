import { describe, expect, it } from 'vitest';
import type { ItemDeletion } from '$lib/api/generated/ItemDeletion';
import {
	cascadeRows,
	confirmLabel,
	DEFAULT_CHOICES,
	deletionQuery,
	hasReferences,
	mentionPlace,
	withCascade
} from './itemDeletion';

function deletion(overrides: Partial<ItemDeletion> = {}): ItemDeletion {
	return {
		id: 'epic',
		deleted: ['epic'],
		references: [],
		references_kept: false,
		mentions: [],
		mutation_caused_warning: false,
		...overrides
	};
}

describe('deletionQuery', () => {
	it('is empty for the defaults', () => {
		expect(deletionQuery(DEFAULT_CHOICES)).toBe('');
	});

	it('joins the cascade fields with commas', () => {
		expect(deletionQuery({ cascade: ['parent', 'depends_on'], keepReferences: false })).toBe(
			'?cascade=parent%2Cdepends_on'
		);
	});

	it('carries both choices', () => {
		expect(deletionQuery({ cascade: ['parent'], keepReferences: true })).toBe(
			'?cascade=parent&keep_references=true'
		);
	});
});

describe('withCascade', () => {
	it('adds a field once', () => {
		const once = withCascade(DEFAULT_CHOICES, 'parent', true);
		expect(withCascade(once, 'parent', true).cascade).toEqual(['parent']);
	});

	it('removes a field and keeps the other choice', () => {
		const choices = { cascade: ['parent', 'depends_on'], keepReferences: true };
		expect(withCascade(choices, 'parent', false)).toEqual({
			cascade: ['depends_on'],
			keepReferences: true
		});
	});
});

describe('cascadeRows', () => {
	const answer = deletion({
		references: [
			{ field: 'parent', remaining: [], deleted: ['login', 'reset'] },
			{ field: 'depends_on', remaining: ['billing'], deleted: [] }
		]
	});

	it('is one row per field of the answer, in its order', () => {
		expect(cascadeRows(answer, { cascade: ['parent'], keepReferences: false })).toEqual([
			{ field: 'parent', cascaded: true, remaining: [], deleted: ['login', 'reset'] },
			{ field: 'depends_on', cascaded: false, remaining: ['billing'], deleted: [] }
		]);
	});

	it('is empty when nobody points at the item', () => {
		expect(cascadeRows(deletion(), DEFAULT_CHOICES)).toEqual([]);
	});
});

describe('hasReferences', () => {
	it('counts only the items that stay', () => {
		const along = deletion({
			references: [{ field: 'parent', remaining: [], deleted: ['login'] }]
		});
		const staying = deletion({
			references: [{ field: 'parent', remaining: ['login'], deleted: [] }]
		});
		expect(hasReferences(along)).toBe(false);
		expect(hasReferences(staying)).toBe(true);
	});
});

describe('confirmLabel', () => {
	it('names one item without a number', () => {
		expect(confirmLabel(deletion())).toBe('Delete item');
		expect(confirmLabel(null)).toBe('Delete item');
	});

	it('carries the number of a cascade', () => {
		expect(confirmLabel(deletion({ deleted: ['login', 'reset', 'epic'] }))).toBe('Delete 3 items');
	});
});

describe('mentionPlace', () => {
	const mention = { id: 'epic', path: 'x', line: 1, unparseable: false };

	it('names a project file by its role', () => {
		expect(mentionPlace({ ...mention, role: 'views' })).toBe('views');
	});

	it('tells a description from an item that does not parse', () => {
		expect(mentionPlace({ ...mention, role: 'items' })).toBe('description');
		expect(mentionPlace({ ...mention, role: 'items', unparseable: true })).toBe(
			'unreadable item'
		);
	});
});
