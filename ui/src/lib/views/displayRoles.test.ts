import { describe, expect, it } from 'vitest';
import { displayPayload, roleOptions, seedDisplay, textRoleCandidates } from './displayRoles';

describe('seedDisplay', () => {
	it('reads every role of a persisted block', () => {
		const seed = seedDisplay({
			title: 'title',
			subtitle: 'assignee',
			color: 'team_color',
			fields: ['id', 'status']
		});
		expect(seed.draft).toEqual({
			title: 'title',
			subtitle: 'assignee',
			color: 'team_color',
			fields: ['id', 'status']
		});
		expect(seed.keepEmptyFields).toBe(false);
		expect(seed.rest).toEqual({});
	});

	it('treats a missing block as every role on default', () => {
		const seed = seedDisplay(undefined);
		expect(seed.draft).toEqual({ title: '', subtitle: '', color: '', fields: [] });
		expect(seed.keepEmptyFields).toBe(false);
	});

	it('tells an explicit empty fields list from an unset one', () => {
		expect(seedDisplay({ fields: [] }).keepEmptyFields).toBe(true);
		expect(seedDisplay({ title: 'title' }).keepEmptyFields).toBe(false);
	});

	it('carries a key it does not know', () => {
		expect(seedDisplay({ title: 'title', badge: 'priority' }).rest).toEqual({ badge: 'priority' });
	});
});

describe('displayPayload', () => {
	const unset = { title: '', subtitle: '', color: '', fields: [] };

	it('leaves the block out when no role is set', () => {
		expect(displayPayload(unset, false, {})).toBeUndefined();
	});

	it('writes only the roles that are set', () => {
		expect(displayPayload({ ...unset, subtitle: 'assignee', color: 'none' }, false, {})).toEqual({
			subtitle: 'assignee',
			color: 'none'
		});
	});

	it('keeps an explicit empty fields list while no field is picked', () => {
		expect(displayPayload(unset, true, {})).toEqual({ fields: [] });
		expect(displayPayload({ ...unset, fields: ['status'] }, true, {})).toEqual({
			fields: ['status']
		});
	});

	it('round-trips a persisted block unchanged', () => {
		const block = { title: 'title', fields: ['id', 'status'], badge: 'priority' };
		const seed = seedDisplay(block);
		expect(displayPayload(seed.draft, seed.keepEmptyFields, seed.rest)).toEqual(block);
	});
});

describe('textRoleCandidates', () => {
	it('puts the virtual id before the schema fields', () => {
		expect(textRoleCandidates(['title', 'status'])).toEqual(['id', 'title', 'status']);
	});

	it('offers id once when the schema declares it too', () => {
		expect(textRoleCandidates(['id', 'title'])).toEqual(['id', 'title']);
	});
});

describe('roleOptions', () => {
	it('offers the candidates as they are when the value is among them or unset', () => {
		expect(roleOptions(['id', 'title'], 'title')).toEqual(['id', 'title']);
		expect(roleOptions(['id', 'title'], '')).toEqual(['id', 'title']);
	});

	it('keeps a value the schema no longer has', () => {
		expect(roleOptions(['id', 'title'], 'gone')).toEqual(['id', 'title', 'gone']);
	});
});
