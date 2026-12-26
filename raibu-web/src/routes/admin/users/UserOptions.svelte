<script lang="ts">
	import Dropdown from '$lib/components/dropdown/Dropdown.svelte';
	import DropdownSeparator from '$lib/components/dropdown/DropdownSeparator.svelte';
	import Icon from '$lib/components/Icon.svelte';
	import type { FunctionArgs, FunctionReturnType } from 'convex/server';
	import { api } from '../../../convex/_generated/api';
	import DropdownItem from '$lib/components/dropdown/DropdownItem.svelte';
	import AlertDialog from '$lib/components/dialog/AlertDialog.svelte';
	import { definedSessionContext } from '$lib/session/session.svelte';
	import { useConvexClient } from 'convex-svelte';
	import { toasterContext } from '$lib/components/toaster/ToastState.svelte';
	import { awaitStripeTask } from '$lib/components/form/FormManager.svelte';

	const session = definedSessionContext.get();
	const convexClient = useConvexClient();

	const toast = toasterContext.get();

	const { user }: { user: FunctionReturnType<typeof api.user.index.users>['page'][number] } =
		$props();

	let isDeleteUserAlertOpen = $state(false);

	const patch = (
		attributes: Pick<
			FunctionArgs<typeof api.user.index.adminPatchUserAttributes>,
			'isAdmin' | 'isEmailVerified' | 'isLocked'
		>
	) => {
		toast.promise(
			convexClient.mutation(api.user.index.adminPatchUserAttributes, {
				sessionToken: session.token,
				userToPatchId: user._id,
				...attributes
			}),
			{
				loading: 'Updating...',
				success: 'Updated!',
				error: 'An unexpected error occurred. Please try again.'
			}
		);
	};
</script>

<Dropdown>
	<Icon class="fa-solid fa-angle-down" label="User options" />

	{#snippet items()}
		{#if user.attributes.isAdmin}
			<DropdownItem onSelect={() => patch({ isAdmin: false })}>
				<Icon class="fa-solid fa-user-check flex-center! w-4" />
				Unset admin
			</DropdownItem>
		{:else}
			<DropdownItem onSelect={() => patch({ isAdmin: true })}>
				<Icon class="fa-solid fa-user flex-center! w-4" />
				Set admin
			</DropdownItem>
		{/if}

		{#if user.attributes.isEmailVerified}
			<DropdownItem onSelect={() => patch({ isEmailVerified: false })}>
				<Icon class="fa-solid fa-envelope-circle-check flex-center! w-4" />
				Unverify email
			</DropdownItem>
		{:else}
			<DropdownItem onSelect={() => patch({ isEmailVerified: true })}>
				<Icon class="fa-solid fa-envelope flex-center! w-4" />
				Verify email
			</DropdownItem>
		{/if}

		{#if user.attributes.isLocked}
			<DropdownItem onSelect={() => patch({ isLocked: false })}>
				<Icon class="fa-solid fa-lock flex-center! w-4" />
				Unlock
			</DropdownItem>
		{:else}
			<DropdownItem onSelect={() => patch({ isLocked: true })}>
				<Icon class="fa-solid fa-lock-open flex-center! w-4" />
				Lock
			</DropdownItem>
		{/if}

		<DropdownSeparator />

		<DropdownItem onSelect={() => (isDeleteUserAlertOpen = true)}>
			<Icon class="fa-solid fa-trash flex-center! w-4" />
			Delete
		</DropdownItem>
	{/snippet}
</Dropdown>

<AlertDialog
	title="Delete User"
	description="You are about to delete the user with the email {user.email}. Are you sure?"
	bind:open={isDeleteUserAlertOpen}
	confirm={async () => {
		const taskId = await convexClient.mutation(api.user.index.adminDeleteUser, {
			sessionToken: session.token,
			userToDeleteId: user._id
		});

		const result = await awaitStripeTask(convexClient, session.token, taskId);
		if (result === undefined) {
			toast.success('Deleted!', {});
		} else {
			toast.error(result.errors[0], {});
		}
	}}
/>
