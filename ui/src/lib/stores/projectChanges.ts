// The signal "the project's files changed": the server's file-change
// ping, handed on to whatever holds data of its own.
//
// A page's load functions are re-run by the layout when the ping
// arrives. A component that fetched for itself (the item form) is not
// reached by that, so it listens here and fetches again. One place
// announces, the layout's ping handler; nothing else does, a save from
// this browser included, because the file it writes pings like any
// other change.

type Listener = () => void;

const listeners = new Set<Listener>();

/** Call `listener` on every project change; returns the way to stop. */
export function onProjectChange(listener: Listener): () => void {
	listeners.add(listener);
	return () => {
		listeners.delete(listener);
	};
}

/** The file-change ping arrived. */
export function announceProjectChange(): void {
	for (const listener of listeners) listener();
}
