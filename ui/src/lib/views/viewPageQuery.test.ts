import { describe, expect, it } from 'vitest';
import { ALL, NO_VALUE, valuePick } from './quickFilter';
import { openItemOf, pickOf, withItem, withoutItem, withPick } from './viewPageQuery';

describe('the open item', () => {
	it('is read from the query', () => {
		expect(openItemOf(new URLSearchParams('?pick=ben&item=task-1'))).toBe('task-1');
		expect(openItemOf(new URLSearchParams('?pick=ben'))).toBeNull();
	});

	it('is opened and swapped without touching the pick', () => {
		expect(withItem('', 'task-1')).toBe('?item=task-1');
		expect(withItem('?pick=ben&item=task-1', 'task-2')).toBe('?pick=ben&item=task-2');
		expect(withItem('?pick=', 'task-1')).toBe('?pick=&item=task-1');
	});

	it('is closed without touching the pick', () => {
		expect(withoutItem('?pick=ben&item=task-1')).toBe('?pick=ben');
		expect(withoutItem('?item=task-1')).toBe('');
	});

	it('keeps the all flag a bare flag', () => {
		expect(withItem('?pick-all', 'task-1')).toBe('?pick-all&item=task-1');
		expect(withoutItem('?pick-all&item=task-1')).toBe('?pick-all');
	});
});

describe('pickOf', () => {
	it('reads a value, the empty value and the all flag', () => {
		expect(pickOf(new URLSearchParams('?pick=ben'))).toEqual(valuePick('ben'));
		expect(pickOf(new URLSearchParams('?pick='))).toEqual(NO_VALUE);
		expect(pickOf(new URLSearchParams('?pick-all'))).toEqual(ALL);
	});

	it('says nothing when the query names no pick', () => {
		expect(pickOf(new URLSearchParams('?item=task-1'))).toBeNull();
	});
});

describe('withPick', () => {
	it('writes each kind of pick', () => {
		expect(withPick('', valuePick('ben'))).toBe('?pick=ben');
		expect(withPick('', NO_VALUE)).toBe('?pick=');
		expect(withPick('', ALL)).toBe('?pick-all');
	});

	it('replaces the pick and keeps the rest of the query', () => {
		expect(withPick('?pick=anna&item=task-1', valuePick('ben'))).toBe('?pick=ben&item=task-1');
		expect(withPick('?pick-all&item=task-1', NO_VALUE)).toBe('?pick=&item=task-1');
	});

	it('round-trips a value that needs encoding', () => {
		const search = withPick('', valuePick('needs review & more'));
		expect(pickOf(new URLSearchParams(search))).toEqual(valuePick('needs review & more'));
		// …also after an item was opened on top of it.
		const withOpenItem = withItem(search, 'task-1');
		expect(pickOf(new URLSearchParams(withOpenItem))).toEqual(valuePick('needs review & more'));
	});
});
