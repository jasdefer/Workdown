import { describe, expect, it } from 'vitest';
import type { ItemDeletion } from '$lib/api/generated/ItemDeletion';
import {
	cascadeRows,
	confirmLabel,
	DEFAULT_CHOICES,
	deletedBelow,
	deletionQuery,
	rememberReferrers,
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

describe('rememberReferrers', () => {
	it('takes the referrers of fields that are not cascaded', () => {
		const answer = deletion({ references: [{ field: 'parent', referrers: ['login'] }] });
		expect(rememberReferrers({}, answer, DEFAULT_CHOICES)).toEqual({ parent: ['login'] });
	});

	it('keeps what it knew of a field once that field is cascaded', () => {
		const seen = { parent: ['login'] };
		const cascaded = { cascade: ['parent'], keepReferences: false };
		// With the children deleted too, an item pointing at a grandchild
		// through the same field would be all the server still lists.
		const answer = deletion({ references: [{ field: 'depends_on', referrers: ['billing'] }] });
		expect(rememberReferrers(seen, answer, cascaded)).toEqual({
			parent: ['login'],
			depends_on: ['billing']
		});
	});
});

describe('rememberReferrers, a field the answer leaves out', () => {
	it('forgets it unless it is cascaded', () => {
		const seen = { parent: ['login'], depends_on: ['billing'] };
		const cascaded = { cascade: ['parent'], keepReferences: false };
		expect(rememberReferrers(seen, deletion(), cascaded)).toEqual({ parent: ['login'] });
	});
});

describe('cascadeRows', () => {
	const linkFields = ['parent', 'depends_on', 'related_to'];
	const seen = { depends_on: ['billing'], parent: ['login', 'reset'] };

	it('shows the fields somebody points through, in schema order', () => {
		expect(cascadeRows(linkFields, seen, DEFAULT_CHOICES)).toEqual([
			{ field: 'parent', cascaded: false, referrers: ['login', 'reset'] },
			{ field: 'depends_on', cascaded: false, referrers: ['billing'] }
		]);
	});

	it('keeps a cascaded row and its names', () => {
		const rows = cascadeRows(linkFields, seen, { cascade: ['parent'], keepReferences: false });
		expect(rows[0]).toEqual({ field: 'parent', cascaded: true, referrers: ['login', 'reset'] });
	});

	it('is empty when nobody points at the item', () => {
		expect(cascadeRows(linkFields, {}, DEFAULT_CHOICES)).toEqual([]);
	});
});

describe('deletedBelow', () => {
	const answer = deletion({ deleted: ['login', 'login-form', 'reset', 'epic'] });

	it('names what the cascaded rows do not', () => {
		const rows = [{ field: 'parent', cascaded: true, referrers: ['login', 'reset'] }];
		expect(deletedBelow(answer, rows)).toEqual(['login-form']);
	});

	it('does not count a row that is not cascaded as naming anything', () => {
		const rows = [{ field: 'parent', cascaded: false, referrers: ['login', 'reset'] }];
		expect(deletedBelow(answer, rows)).toEqual(['login', 'login-form', 'reset']);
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
