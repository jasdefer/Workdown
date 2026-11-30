import { describe, it, expect } from 'vitest';
import {
	VIEW_KIND_CONTROLS,
	VIEW_KINDS,
	fieldFits,
	isDefinitionComplete,
	slotOptions
} from './viewKinds';

describe('VIEW_KINDS', () => {
	// Completeness is a compile-time matter now: the picker list is derived
	// from a `Record<ViewType, string>`, so a missing kind cannot get past
	// `npm run check`. What a test can still add is that every listed kind
	// actually has inputs to offer, which no type expresses.
	it('gives every kind but the table at least one control', () => {
		// A table is defined by its display roles alone, which the form
		// edits for every kind; every other kind needs a slot of its own.
		for (const kind of VIEW_KINDS) {
			if (kind === 'table') continue;
			expect(VIEW_KIND_CONTROLS[kind].length).toBeGreaterThan(0);
		}
		expect(VIEW_KIND_CONTROLS.table).toEqual([]);
	});
});

describe('fieldFits', () => {
	it('accepts any field when the list is empty', () => {
		expect(fieldFits('date', [])).toBe(true);
	});

	it('constrains to the listed types otherwise', () => {
		expect(fieldFits('choice', ['choice', 'string'])).toBe(true);
		expect(fieldFits('date', ['choice', 'string'])).toBe(false);
	});
});

describe('slotOptions', () => {
	const fields = [
		{ name: 'status', field_type: 'choice', inverse: null },
		{ name: 'depends_on', field_type: 'links', inverse: 'dependents' },
		{ name: 'related_to', field_type: 'links', inverse: null }
	] as const;

	it('never offers id, even when the schema declares it', () => {
		const declared = [{ name: 'id', field_type: 'string', inverse: null }, ...fields] as const;
		const slot = { accepts: [], inverseNames: false } as const;
		expect(slotOptions(declared, slot).map((option) => option.value)).toEqual([
			'status',
			'depends_on',
			'related_to'
		]);
	});

	it('offers the fields of an accepted type, in schema order', () => {
		const slot = { accepts: ['link', 'links'], inverseNames: false } as const;
		expect(slotOptions(fields, slot).map((option) => option.value)).toEqual([
			'depends_on',
			'related_to'
		]);
	});

	it('adds a declared inverse name after its relation when the slot takes them', () => {
		const slot = { accepts: ['link', 'links'], inverseNames: true } as const;
		expect(slotOptions(fields, slot)).toEqual([
			{ value: 'depends_on', label: 'depends_on' },
			{ value: 'dependents', label: 'dependents (depends_on, reversed)' },
			{ value: 'related_to', label: 'related_to' }
		]);
	});
});

describe('isDefinitionComplete', () => {
	it('requires the mandatory field slot for a board', () => {
		expect(isDefinitionComplete('board', {})).toBe(false);
		expect(isDefinitionComplete('board', { field: 'status' })).toBe(true);
	});

	it('ignores optional slots (graph group_by)', () => {
		expect(isDefinitionComplete('graph', { field: 'depends_on' })).toBe(true);
	});

	it('accepts a table as it is: it has no slot of its own', () => {
		expect(isDefinitionComplete('table', {})).toBe(true);
	});

	it('requires gantt start plus end or duration', () => {
		expect(isDefinitionComplete('gantt', { start: 'start_date' })).toBe(false);
		expect(isDefinitionComplete('gantt', { start: 'start_date', end: 'end_date' })).toBe(true);
		expect(isDefinitionComplete('gantt', { start: 'start_date', duration: 'estimate' })).toBe(true);
	});

	it('requires at least one metric row with an aggregate', () => {
		expect(isDefinitionComplete('metric', { metrics: [] })).toBe(false);
		expect(isDefinitionComplete('metric', { metrics: [{ label: 'x' }] })).toBe(false);
		expect(isDefinitionComplete('metric', { metrics: [{ aggregate: 'count' }] })).toBe(true);
	});

	it('requires group_by and aggregate for a bar chart, value optional', () => {
		expect(isDefinitionComplete('bar_chart', { group_by: 'status' })).toBe(false);
		expect(isDefinitionComplete('bar_chart', { group_by: 'status', aggregate: 'count' })).toBe(
			true
		);
	});
});
