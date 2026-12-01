import { afterEach, describe, expect, it } from 'vitest';
import {
	ALL,
	NO_VALUE,
	loadPick,
	pickForPage,
	pickRequestParam,
	samePick,
	savePick,
	valuePick
} from './quickFilter';
import {
	installStorageStub,
	installThrowingStorageStub,
	removeStorageStub
} from '$lib/testing/storageStub';

afterEach(removeStorageStub);

describe('pickRequestParam', () => {
	it('sends the value, the empty string for no value, nothing for all', () => {
		expect(pickRequestParam(valuePick('ben'))).toBe('ben');
		expect(pickRequestParam(NO_VALUE)).toBe('');
		expect(pickRequestParam(ALL)).toBeUndefined();
	});
});

describe('samePick', () => {
	it('compares values by value and the rest by kind', () => {
		expect(samePick(valuePick('ben'), valuePick('ben'))).toBe(true);
		expect(samePick(valuePick('ben'), valuePick('anna'))).toBe(false);
		expect(samePick(ALL, NO_VALUE)).toBe(false);
		expect(samePick(NO_VALUE, NO_VALUE)).toBe(true);
	});
});

describe('the remembered pick', () => {
	it('is kept per view', () => {
		installStorageStub();
		savePick('board', valuePick('anna'));
		expect(loadPick('board')).toEqual(valuePick('anna'));
		expect(loadPick('table')).toBeNull();
	});

	it('remembers all and no value as picks of their own', () => {
		installStorageStub();
		savePick('board', ALL);
		expect(loadPick('board')).toEqual(ALL);
		savePick('board', NO_VALUE);
		expect(loadPick('board')).toEqual(NO_VALUE);
	});

	it('is forgotten with null', () => {
		const backing = installStorageStub();
		savePick('board', valuePick('anna'));
		savePick('board', null);
		expect(loadPick('board')).toBeNull();
		expect(backing.size).toBe(0);
	});

	it('reads a stored value it does not understand as none', () => {
		const backing = installStorageStub();
		backing.set('workdown.quickFilter.board', 'not json');
		expect(loadPick('board')).toBeNull();
		backing.set('workdown.quickFilter.board', '{"kind":"value"}');
		expect(loadPick('board')).toBeNull();
	});

	it('survives a missing or blocked store', () => {
		expect(loadPick('board')).toBeNull();
		savePick('board', ALL);
		installThrowingStorageStub();
		expect(loadPick('board')).toBeNull();
		savePick('board', ALL);
	});
});

describe('pickForPage', () => {
	it('prefers the address over the remembered pick', () => {
		installStorageStub();
		savePick('board', valuePick('anna'));
		expect(pickForPage(valuePick('ben'), 'board')).toEqual({
			pick: valuePick('ben'),
			remembered: false
		});
	});

	it('falls back to the remembered pick, and says so', () => {
		installStorageStub();
		savePick('board', valuePick('anna'));
		expect(pickForPage(null, 'board')).toEqual({
			pick: valuePick('anna'),
			remembered: true
		});
	});

	it('shows everything when nothing is said and nothing remembered', () => {
		installStorageStub();
		expect(pickForPage(null, 'board')).toEqual({ pick: ALL, remembered: false });
	});
});
