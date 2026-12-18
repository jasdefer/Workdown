import { describe, expect, it } from 'vitest';
import { afterEvent, UNTOUCHED, type CommitState, type EditEvent } from './deferredCommit';

const STORED = '2026-12-18';

/** Feed events through in order; report which of them committed. */
function run(
	events: [EditEvent, string][],
	commitsPicked: boolean,
	stored: string = STORED
): boolean[] {
	let state: CommitState = UNTOUCHED;
	return events.map(([event, raw]) => {
		const decision = afterEvent(state, event, raw, stored, commitsPicked);
		state = decision.state;
		return decision.commit;
	});
}

const key = (name: string): EditEvent => ({ kind: 'key', key: name });
const pointer: EditEvent = { kind: 'pointer' };
const input: EditEvent = { kind: 'input' };
const change: EditEvent = { kind: 'change' };
const leave: EditEvent = { kind: 'leave' };

describe('afterEvent', () => {
	it('holds a typed date back until the input is left', () => {
		// "12" into the day segment: the "1" already forms a valid date.
		expect(
			run(
				[
					[pointer, STORED],
					[key('1'), STORED],
					[input, '2026-12-01'],
					[change, '2026-12-01'],
					[key('2'), '2026-12-01'],
					[input, '2026-12-12'],
					[change, '2026-12-12'],
					[leave, '2026-12-12']
				],
				true
			)
		).toEqual([false, false, false, false, false, false, false, true]);
	});

	it('commits on Enter, and not again on leaving', () => {
		expect(
			run(
				[
					[key('5'), STORED],
					[input, '2026-12-05'],
					[change, '2026-12-05'],
					[key('Enter'), '2026-12-05'],
					[leave, '2026-12-05']
				],
				true
			)
		).toEqual([false, false, false, true, false]);
	});

	it('commits a picked date at once, and not again on leaving', () => {
		expect(
			run(
				[
					[pointer, STORED],
					[input, '2026-12-24'],
					[change, '2026-12-24'],
					[leave, '2026-12-24']
				],
				true
			)
		).toEqual([false, false, true, false]);
	});

	it('takes a change after the pointer returned as picked, even after typing', () => {
		expect(
			run(
				[
					[key('5'), STORED],
					[input, '2026-12-05'],
					[change, '2026-12-05'],
					[pointer, '2026-12-05'],
					[input, '2026-12-24'],
					[change, '2026-12-24']
				],
				true
			)
		).toEqual([false, false, false, false, false, true]);
	});

	it('holds a stepped number back until the input is left', () => {
		// Spinner clicks: no key, yet a number waits like typed text.
		expect(
			run(
				[
					[pointer, '3'],
					[input, '4'],
					[change, '4'],
					[input, '5'],
					[change, '5'],
					[leave, '5']
				],
				false,
				'3'
			)
		).toEqual([false, false, false, false, false, true]);
	});

	it('commits nothing when the value is back where it started', () => {
		expect(
			run(
				[
					[key('ArrowUp'), '3'],
					[input, '4'],
					[key('ArrowDown'), '4'],
					[input, '3'],
					[leave, '3']
				],
				false,
				'3'
			)
		).toEqual([false, false, false, false, false]);
	});

	it('commits nothing when the input was only passed through', () => {
		// A stored value a date input cannot show reads as empty.
		expect(
			run(
				[
					[key('Tab'), ''],
					[leave, '']
				],
				true,
				'soon'
			)
		).toEqual([false, false]);
		expect(run([[key('Enter'), '']], true, 'soon')).toEqual([false]);
	});
});
