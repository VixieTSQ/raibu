<script lang="ts">
	import type { Stream } from '../../../convex/user/stream';
	import { definedSessionContext } from '$lib/session/session.svelte';
	import { useConvexClient } from 'convex-svelte';
	import { Dialog } from 'bits-ui';
	import Icon from '$lib/components/Icon.svelte';
	import FormInlineTextInput from '../../admin/servers/FormInlineTextInput.svelte';
	import Form from '$lib/components/form/Form.svelte';
	import z from 'zod/v4';
	import FormManager from '$lib/components/form/FormManager.svelte';
	import { toasterContext } from '$lib/components/toaster/ToastState.svelte';
	import { api } from '../../../convex/_generated/api';
	import { tick } from 'svelte';

	const convexClient = useConvexClient();
	const session = definedSessionContext.get();

	const toast = toasterContext.get();

	const {
		stream
	}: {
		stream: Stream;
	} = $props();

	let editing = $state(false);

	const schema = z.strictObject({
		title: z.string().min(1, 'This is required')
	});
	class StreamTitleEditorManager extends FormManager<typeof schema> {
		constructor() {
			super(schema);
		}

		protected onSuccessfulSubmit = async (data: z.output<typeof schema>) => {
			if (data.title === stream.name) {
				editing = false;

				return;
			}

			const promise = convexClient.mutation(
				api.user.stream.index.patchStream,
				{ sessionToken: session.token, streamId: stream._id, name: data.title },
				{
					optimisticUpdate: (localStore) => {
						const currentStreams =
							localStore.getQuery(api.user.stream.index.getStreams, {
								sessionToken: session.token
							}) ?? [];

						localStore.setQuery(api.user.stream.index.getStreams, { sessionToken: session.token }, [
							...currentStreams.filter((queryStream) => queryStream._id !== stream._id),
							{ ...stream, name: data.title }
						]);
					}
				}
			);

			editing = false;

			toast.promise(promise, {
				loading: 'Updating...',
				success: 'Updated!',
				error: 'An unexpected error occurred. Please try again.'
			});

			await tick();
			await promise;
		};
	}
</script>

{#if editing}
	{@const manager = new StreamTitleEditorManager()}

	<Form {manager} class="relative">
		{#snippet formChildren({ inputs })}
			<FormInlineTextInput
				name={inputs.title}
				label="Stream name"
				value={stream.name}
				errorSide="top"
				class="text-lg"
				exclusive={{
					onClose: () => {
						manager.onSubmit();
					},
					onCancel: () => {
						editing = false;
					}
				}}
			/>

			<div class="absolute -left-1 bottom-[calc(-100%_-_(var(--spacing)_*_3))] flex gap-1">
				<button
					class="bg-secondary-300 flex-center not-active:shadow-sm active:inset-shadow-xs/40 size-8 rounded-sm"
					type="submit"
				>
					<Icon class="fa-solid fa-check" label="Save" />
				</button>
				<button
					class="bg-secondary-300 flex-center not-active:shadow-sm active:inset-shadow-xs/40 size-8 rounded-sm"
					type="button"
					onclick={() => (editing = false)}
				>
					<Icon class="fa-solid fa-xmark" label="Cancel" />
				</button>
			</div>
		{/snippet}
	</Form>
{:else}
	<div class="relative h-[calc(1lh+1px)] w-fit rounded-lg text-lg">
		<Dialog.Title>
			{stream.name}
		</Dialog.Title>

		<button
			class="absolute -inset-x-2 -inset-y-0.5 -right-8 flex items-center justify-end rounded pr-2 text-xs text-neutral-100/50 outline-0 hover:bg-neutral-100/5 hover:text-neutral-200"
			onclick={() => (editing = true)}
		>
			<Icon class="fa-solid fa-pen" label="Edit" />
		</button>
	</div>
{/if}
