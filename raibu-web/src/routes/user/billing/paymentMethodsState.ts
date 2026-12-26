import { crossfade, type CrossfadeParams, type TransitionConfig } from 'svelte/transition';
import { type DndContextProps } from '@dnd-kit-svelte/core';
import { arrayMove } from '@dnd-kit-svelte/sortable';
import { Machine, type MachineDefinition } from '$lib/notSoFiniteStateMachine.svelte';
import { Context } from 'runed';
import { assert } from '$lib/utils';
import type { Id } from '../../../convex/_generated/dataModel';
import type { FunctionReturnType } from 'convex/server';
import type { api } from '../../../convex/_generated/api';

export type PaymentMethodType = FunctionReturnType<
	typeof api.user.customer.paymentMethods.getPaymentMethods
>['page'][number];

type CrossfadeHalf = (
	node: any,
	params: CrossfadeParams & {
		key: any;
	}
) => () => TransitionConfig;
type LoadedData = {
	count: number;
	pageIndex: number;
	paymentMethods: PaymentMethodType[];
	crossfade: { send: CrossfadeHalf; receive: CrossfadeHalf };
};
type Variants = {
	loading: Record<never, never>;
	idle: LoadedData;
	dragging: LoadedData & { draggingId: Id<'paymentMethods'> };
	draggingOverDefaultPaymentMethod: LoadedData & { draggingId: Id<'paymentMethods'> };
	awaitingSetDefaultPaymentMethod: LoadedData & { draggingId: Id<'paymentMethods'> };
};

function load(count: number, pageIndex: number, paymentMethods: PaymentMethodType[]) {
	const [send, receive] = crossfade({
		duration: 300
	});

	return {
		name: 'idle' as const,
		state: { count, pageIndex, paymentMethods, crossfade: { send, receive } }
	};
}
const definition = {
	loading: {
		load
	},
	idle: {
		load,
		startDragging(id: Id<'paymentMethods'>) {
			return { name: 'dragging' as const, state: { ...this, draggingId: id } };
		}
	},
	dragging: {
		load,
		drop() {
			const { draggingId: _, ...rest } = this;

			return { name: 'idle', state: { ...rest } };
		},
		dragOver(overId: Id<'paymentMethods'>) {
			if (overId === 'default') {
				return {
					name: 'draggingOverDefaultPaymentMethod',
					state: this
				};
			}

			const oldIndex = this.paymentMethods.findIndex((method) => method._id === this.draggingId);
			const newIndex =
				overId === 'additional'
					? this.paymentMethods.length
					: this.paymentMethods.findIndex((method) => method._id === overId);

			const paymentMethods = arrayMove(this.paymentMethods, oldIndex, newIndex);

			return { name: 'dragging', state: { ...this, paymentMethods } };
		}
	},
	draggingOverDefaultPaymentMethod: {
		load,
		drop() {
			return {
				name: 'awaitingSetDefaultPaymentMethod',
				state: this
			};
		},
		dragOver(overId: string) {
			if (overId === 'default') {
				return {
					name: 'draggingOverDefaultPaymentMethod',
					state: this
				};
			}

			const oldIndex = this.paymentMethods.findIndex((method) => method._id === this.draggingId);
			const newIndex =
				overId === 'additional'
					? this.paymentMethods.length
					: this.paymentMethods.findIndex((method) => method._id === overId);

			const paymentMethods = arrayMove(this.paymentMethods, oldIndex, newIndex);

			return { name: 'dragging', state: { ...this, paymentMethods } };
		}
	},
	awaitingSetDefaultPaymentMethod: {
		load,
		cancel() {
			const { draggingId: _, ...rest } = this;

			return { name: 'idle', state: rest };
		}
	}
} as const satisfies MachineDefinition<Variants>;

type PaymentMethodState = Machine<typeof definition, Variants>;
export const paymentMethodsStateContext = new Context<PaymentMethodState>('paymentMethodsState');
export const setPaymentMethodsStateContext = () => {
	const paymentMethodsState = new Machine<typeof definition, Variants>(
		{ name: 'loading', state: {} },
		definition
	);
	paymentMethodsStateContext.set(paymentMethodsState);

	return paymentMethodsState;
};

export const getDndAccessibility: (
	state: PaymentMethodState
) => DndContextProps['accessibility'] = (state) => ({
	screenReaderInstructions: {
		draggable: `To pick up a payment method, press space or enter. 
While dragging, use the arrow keys to update the payment method's position in the list, or prime and unprime the method to be set as default.
Press space or enter again to drop the payment method in a new position, or press escape to cancel.`
	},
	announcements: {
		onDragStart({ active }) {
			assert(state.current.name !== 'loading');

			const index = state.current.state.paymentMethods.findIndex(
				(method) => method._id === active.id
			);
			assert(index !== undefined);

			return `Payment method at position ${index + 1} was picked up.`;
		},
		onDragOver({ over }) {
			if (over === null) {
				return `Payment method is no longer over a droppable area.`;
			}

			if (over.id === 'default') {
				return `Payment method was primed to set as default.`;
			} else {
				assert(state.current.name !== 'loading');

				const length = state.current.state.paymentMethods.length;
				const index =
					over.id === 'additional'
						? length
						: state.current.state.paymentMethods.findIndex((method) => method._id === over.id);
				assert(index !== undefined);

				return `Payment method was moved to position ${index + 1} of ${length}`;
			}
		},
		onDragEnd({ over }) {
			if (over?.id === 'default') {
				return `Payment method was dropped into the default payment method slot. Please confirm modification.`;
			} else {
				return `Payment method was dropped.`;
			}
		},
		onDragCancel() {
			return `Dragging was cancelled. Payment method was dropped.`;
		}
	}
});
