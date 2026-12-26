<script lang="ts">
	import Dropdown from '$lib/components/dropdown/Dropdown.svelte';
	import DropdownItem from '$lib/components/dropdown/DropdownItem.svelte';
	import DropdownSeparator from '$lib/components/dropdown/DropdownSeparator.svelte';
	import Icon from '$lib/components/Icon.svelte';
	import AlertDialog from '$lib/components/dialog/AlertDialog.svelte';
	import { useConvexClient } from 'convex-svelte';
	import type { PaymentMethodType } from './paymentMethodsState';
	import { api } from '../../../convex/_generated/api';
	import { awaitStripeTask, waitOnInvalidation } from '$lib/components/form/FormManager.svelte';
	import { toasterContext } from '$lib/components/toaster/ToastState.svelte';
	import { definedSessionContext } from '$lib/session/session.svelte';

	const convexClient = useConvexClient();
	const session = definedSessionContext.get();

	const toast = toasterContext.get();

	let {
		paymentMethod,
		isDefault
	}: {
		isDefault: boolean;
		paymentMethod: PaymentMethodType;
	} = $props();

	let isSetDefaultAlertOpen = $state(false);
	let isDeleteAlertOpen = $state(false);
</script>

<Dropdown class="focus-visible:text-primary-300 p-2 outline-0" alt>
	<Icon class="fa-solid fa-ellipsis-vertical" />

	{#snippet items()}
		{#if !isDefault}
			<DropdownItem
				onSelect={() => {
					isSetDefaultAlertOpen = true;
				}}
			>
				<Icon class="fa-solid fa-gear w-4" />
				Set default
			</DropdownItem>

			<DropdownSeparator />
		{/if}

		<DropdownItem
			onSelect={() => {
				void navigator.clipboard
					.writeText(paymentMethod.paymentMethodId)
					.then(() => toast.success('Copied!', {}));
			}}
		>
			<Icon class="fa-solid fa-copy w-4" />
			Copy ID
		</DropdownItem>
		{#if !isDefault}
			<DropdownItem
				class="text-primary-300"
				onSelect={() => {
					isDeleteAlertOpen = true;
				}}
			>
				<Icon class="fa-solid fa-trash w-4" />
				Delete
			</DropdownItem>
		{/if}
	{/snippet}
</Dropdown>

<AlertDialog
	title="Set Default Payment Method"
	description="This payment method will be charged on the next renewal of your subscription. Are you sure?"
	bind:open={isSetDefaultAlertOpen}
	confirm={async () => {
		const taskId = await convexClient.mutation(
			api.user.customer.paymentMethods.setDefaultPaymentMethod,
			{ sessionToken: session.token, paymentMethodId: paymentMethod._id }
		);

		const result = await awaitStripeTask(convexClient, session.token, taskId);
		if (result === undefined) {
			await waitOnInvalidation(convexClient, session.token);

			toast.success('Updated!', {});
		} else {
			toast.error(result.errors[0], {});
		}
	}}
/>

<AlertDialog
	title="Delete Payment Method"
	description={isDefault
		? 'This will delete the payment method from your account and leave your subscription past due upon the next renewal date unless you set another payment method to default. Are you sure?'
		: 'This will delete the payment method from your account. You can add it again at a later time. Are you sure?'}
	bind:open={isDeleteAlertOpen}
	confirm={async () => {
		const taskId = await convexClient.mutation(
			api.user.customer.paymentMethods.deletePaymentMethod,
			{ sessionToken: session.token, paymentMethodId: paymentMethod._id }
		);

		const result = await awaitStripeTask(convexClient, session.token, taskId);
		if (result === undefined) {
			await waitOnInvalidation(convexClient, session.token);

			toast.success('Deleted!', {});
		} else {
			toast.error(result.errors[0], {});
		}
	}}
/>
