import { describe, expect, it } from 'vitest';
import type { ItemDeletion } from '$lib/api/generated/ItemDeletion';
import {
	cascadeRows,
	confirmLabel,
	DEFAULT_CHOICES,
	deletedAlong,
	deletionQuery,
	timerBlock,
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
	const linkFields = ['parent', 'depends_on', 'related_to'];

	it('shows the fields somebody points through, in schema order', () => {
		const answer = deletion({
			references: [
				{ field: 'depends_on', referrers: ['billing'] },
				{ field: 'parent', referrers: ['login', 'reset'] }
			]
		});
		expect(cascadeRows(linkFields, answer, DEFAULT_CHOICES)).toEqual([
			{ field: 'parent', cascaded: false, referrers: ['login', 'reset'] },
			{ field: 'depends_on', cascaded: false, referrers: ['billing'] }
		]);
	});

	it('keeps a cascaded field whose referrers are all deleted', () => {
		const answer = deletion({ deleted: ['login', 'epic'] });
		expect(cascadeRows(linkFields, answer, { cascade: ['parent'], keepReferences: false })).toEqual(
			[{ field: 'parent', cascaded: true, referrers: [] }]
		);
	});

	it('is empty when nobody points at the item', () => {
		expect(cascadeRows(linkFields, deletion(), DEFAULT_CHOICES)).toEqual([]);
	});
});

describe('deletedAlong', () => {
	it('leaves out the item the reader opened', () => {
		expect(deletedAlong(deletion({ deleted: ['login', 'reset', 'epic'] }))).toEqual([
			'login',
			'reset'
		]);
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

describe('timerBlock', () => {
	const answer = deletion({ deleted: ['login', 'epic'] });

	it('blocks when the timer runs on a deleted item', () => {
		expect(timerBlock(answer, 'login')).toContain("'login'");
	});

	it('lets a deletion through that leaves the timed item alone', () => {
		expect(timerBlock(answer, 'billing')).toBeNull();
		expect(timerBlock(answer, null)).toBeNull();
	});
});
