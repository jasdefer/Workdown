// When an input that is edited in several steps hands its value over.
//
// A text input reports a change once, when it is left or Enter is
// pressed. A date or a number input reports one per step: a date as
// soon as its segments form a valid date, so the "1" of "12" already
// counts, and a number on every arrow key, spinner click and wheel
// tick. Committing each of those saves a value nobody meant.
//
// So these two commit like a text input does, on Enter or on leaving,
// with one exception: a date picked from the calendar popup is one
// deliberate step and is committed at once. The popup reports nothing
// of its own, so a change counts as picked when no key was pressed
// since the pointer last touched the input.
//
// An edit that was neither confirmed with Enter nor left is not
// committed: an input removed while it has the focus (Escape closing
// the item dialog) reports no leaving, and that is the cancel it reads
// as.
//
// Pure: `ValueEditor` feeds every event through `afterEvent` and
// commits when told to.

/** What happened to the input. */
export type EditEvent =
	| { kind: 'pointer' }
	| { kind: 'key'; key: string }
	| { kind: 'input' }
	| { kind: 'change' }
	| { kind: 'leave' };

/** What one input has seen since it was entered or last committed. */
export interface CommitState {
	/** A key was pressed since the pointer last touched the input. */
	typed: boolean;
	/** The input's value was changed and not yet committed. */
	edited: boolean;
}

export const UNTOUCHED: CommitState = { typed: false, edited: false };

export interface CommitDecision {
	state: CommitState;
	commit: boolean;
}

/**
 * The state after `event`, and whether the input's value is committed
 * now. `raw` is the input's value at the event and `stored` the value
 * it was given; `commitsPicked` says whether a change made without the
 * keyboard is committed at once (a date) or waits like any other (a
 * number).
 *
 * Nothing is committed unless the value was edited, so passing through
 * an input never writes: one showing a stored value it cannot display
 * reads as empty, and would otherwise erase it.
 */
export function afterEvent(
	state: CommitState,
	event: EditEvent,
	raw: string,
	stored: string,
	commitsPicked: boolean
): CommitDecision {
	const differs = raw !== stored;
	switch (event.kind) {
		case 'pointer':
			return { state: { ...state, typed: false }, commit: false };
		case 'key':
			if (event.key !== 'Enter') return { state: { ...state, typed: true }, commit: false };
			return { state: { typed: true, edited: false }, commit: state.edited && differs };
		case 'input':
			return { state: { ...state, edited: true }, commit: false };
		case 'change':
			if (commitsPicked && !state.typed) {
				return { state: { ...state, edited: false }, commit: differs };
			}
			return { state: { ...state, edited: true }, commit: false };
		case 'leave':
			return { state: UNTOUCHED, commit: state.edited && differs };
	}
}
