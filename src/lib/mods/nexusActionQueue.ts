export type ActionQueueKey = "endorsements" | "tracked" | "updates" | "disabled" | "conflicts";

export type ActionQueueChip = {
    key: ActionQueueKey;
    count: number;
    label: string;
    note: string;
    selected: boolean;
};
