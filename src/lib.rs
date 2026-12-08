#![no_std]

use soroban_sdk::{
    contract, contracterror, contractevent, contractimpl, contracttype, token, Address, Bytes,
    BytesN, Env, Vec,
};

const DAY_IN_LEDGERS: u32 = 17_280;
const TTL_RENEWAL_THRESHOLD: u32 = DAY_IN_LEDGERS * 30;
const TTL_RENEWAL_TARGET: u32 = DAY_IN_LEDGERS * 365;
const MAX_ALLOWED_RECIPIENTS: u32 = 50;
const MAX_GOVERNANCE_SIGNERS: u32 = 10;
const MAX_APPROVERS: u32 = 10;
const MIN_GOVERNANCE_DELAY: u32 = 10;
const MIN_HIGH_VALUE_DELAY: u32 = 5;
const AUDIT_SCHEMA_VERSION: u32 = 1;
const AUDIT_DOMAIN: &[u8] = b"STELLOC/AUDIT/V1";

// The reference is a fixed-size, domain-separated digest of off-chain evidence.
// A zero digest cannot commit to any useful evidence.
const ZERO_DIGEST: [u8; 32] = [0; 32];

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum Error {
    AlreadyInitialized = 1,
    NotInitialized = 2,
    AllocationAlreadyExists = 3,
    AllocationNotFound = 4,
    PaymentNotFound = 5,
    InvalidAmount = 6,
    InsufficientAllocationBalance = 7,
    RecipientNotAllowed = 8,
    PaymentLimitExceeded = 9,
    AllocationExpired = 10,
    PaymentAlreadyApproved = 11,
    PaymentNotApproved = 12,
    PaymentAlreadyExecuted = 13,
    ApproverMustDifferFromOwner = 14,
    TokenNotAllowed = 15,
    AllocationNotExpired = 16,
    NoFundsToReclaim = 17,
    PaymentIdOverflow = 18,
    NoAllowedRecipients = 19,
    ExpiryNotInFuture = 20,
    TooManyAllowedRecipients = 21,
    DuplicateRecipient = 22,
    InvalidRecipient = 23,
    ReservationsOutstanding = 24,
    BudgetInvariantViolation = 25,
    PaymentCancelled = 26,
    PaymentAlreadyCancelled = 27,
    GuardianNotConfigured = 28,
    GuardianAlreadyConfigured = 29,
    GuardianMustDiffer = 30,
    ChangeNotScheduled = 31,
    ChangeTimelocked = 32,
    ScheduleOverflow = 33,
    VaultPaused = 34,
    VaultAlreadyPaused = 35,
    VaultNotPaused = 36,
    InvalidApprovalPolicy = 37,
    ApproverNotAllowed = 38,
    DuplicateApproval = 39,
    RequesterCannotApprove = 40,
    ApprovalSnapshotNotFound = 41,
    PaymentTimelocked = 42,
    PolicyAlreadyScheduled = 43,
    GovernanceNotConfigured = 44,
    GovernanceAlreadyConfigured = 45,
    InvalidGovernance = 46,
    InsufficientGovernanceApprovals = 47,
    UnauthorizedGovernanceSigner = 48,
    InvalidStateTransition = 49,
    AllocationPaused = 50,
    AllocationClosed = 51,
    PaymentRevoked = 52,
    RoleRotationInvalid = 53,
    EpochOverflow = 54,
    InvalidRefundDestination = 55,
    InvalidFundingSource = 56,
    IncompatibleToken = 57,
    UnsupportedTokenDecimals = 58,
    UnexpectedTokenBalance = 59,
    InvalidEvidenceDigest = 60,
    AuditSequenceOverflow = 61,
    PaymentRejected = 62,
}

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    Admin,
    Allocation(u64),
    Payment(u64),
    NextPaymentId,
    AllowedToken(Address),
    TokenDecimals(Address),
    Governance,
    AllocationState(u64),
    RoleEpoch(u64),
    PaymentEpoch(u64),
    VaultPaused,
    ScheduledTokenChange(Address),
    Accounting(u64),
    RecipientPolicyVersion(u64),
    ScheduledRecipients(u64),
    ApprovalPolicy(u64),
    ScheduledApprovalPolicy(u64),
    PaymentApproval(u64),
    CancelledPayment(u64),
    AuditCheckpoint(u64),
    RejectedPayment(u64),
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Governance {
    pub signers: Vec<Address>,
    pub threshold: u32,
    pub version: u64,
}

#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AllocationState {
    Created,
    Configured,
    Funded,
    Active,
    Paused,
    Expired,
    Closed,
    Refunded,
}

#[contractevent]
pub struct GovernanceChanged {
    #[topic]
    pub version: u64,
    pub signers: Vec<Address>,
    pub threshold: u32,
}

#[contractevent]
pub struct AllocationStateChanged {
    #[topic]
    pub allocation_id: u64,
    pub previous: AllocationState,
    pub current: AllocationState,
}

#[contractevent]
pub struct AllocationRolesRotated {
    #[topic]
    pub allocation_id: u64,
    pub previous_owner: Address,
    pub previous_approver: Address,
    pub new_owner: Address,
    pub new_approver: Address,
    pub epoch: u64,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Allocation {
    pub id: u64,
    pub owner: Address,
    pub approver: Address,
    pub refund_address: Address,
    pub token: Address,
    pub balance: i128,
    pub per_payment_limit: i128,
    pub expires_at_ledger: u32,
    pub allowed_recipients: Vec<Address>,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AllocationPolicy {
    pub id: u64,
    pub owner: Address,
    pub approver: Address,
    pub refund_address: Address,
    pub token: Address,
    pub per_payment_limit: i128,
    pub expires_at_ledger: u32,
    pub allowed_recipients: Vec<Address>,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Payment {
    pub id: u64,
    pub allocation_id: u64,
    pub recipient: Address,
    pub amount: i128,
    pub reference: soroban_sdk::BytesN<32>,
    pub approved: bool,
    pub executed: bool,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AllocationAccounting {
    pub funded: i128,
    pub reserved: i128,
    pub approved: i128,
    pub spent: i128,
    pub refunded: i128,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ApprovalPolicy {
    pub approvers: Vec<Address>,
    pub threshold: u32,
    pub high_value_from: i128,
    pub high_value_delay: u32,
    pub version: u64,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PaymentApproval {
    pub approvers: Vec<Address>,
    pub threshold: u32,
    pub approved_by: Vec<Address>,
    pub ready_at_ledger: u32,
    pub policy_version: u64,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ScheduledTokenChange {
    pub allowed: bool,
    pub execute_at_ledger: u32,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ScheduledRecipientChange {
    pub recipients: Vec<Address>,
    pub execute_at_ledger: u32,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ScheduledApprovalChange {
    pub policy: ApprovalPolicy,
    pub execute_at_ledger: u32,
}

#[contractevent]
pub struct TokenChangeScheduled {
    #[topic]
    pub token: Address,
    pub allowed: bool,
    pub execute_at_ledger: u32,
}

#[contractevent]
pub struct TokenChangeCancelled {
    #[topic]
    pub token: Address,
}

#[contractevent]
pub struct PolicyChangeCancelled {
    #[topic]
    pub allocation_id: u64,
    pub change_type: u32,
}

#[contractevent]
pub struct RecipientChangeScheduled {
    #[topic]
    pub allocation_id: u64,
    pub execute_at_ledger: u32,
}

#[contractevent]
pub struct RecipientsChanged {
    #[topic]
    pub allocation_id: u64,
    pub version: u64,
    pub recipients: Vec<Address>,
}

#[contractevent]
pub struct ApprovalChangeScheduled {
    #[topic]
    pub allocation_id: u64,
    pub execute_at_ledger: u32,
}

#[contractevent]
pub struct ApprovalPolicyChanged {
    #[topic]
    pub allocation_id: u64,
    pub version: u64,
    pub threshold: u32,
    pub high_value_from: i128,
    pub high_value_delay: u32,
}

#[contractevent]
pub struct PaymentApprovalRecorded {
    #[topic]
    pub payment_id: u64,
    pub approver: Address,
    pub count: u32,
    pub threshold: u32,
}

#[contractevent]
pub struct PaymentCancelledEvent {
    #[topic]
    pub payment_id: u64,
    pub allocation_id: u64,
    pub amount: i128,
}

#[contractevent]
pub struct PaymentRejectedEvent {
    #[topic]
    pub payment_id: u64,
    pub allocation_id: u64,
    pub rejected_by: Address,
    pub amount: i128,
    pub reference: BytesN<32>,
}

#[contractevent]
pub struct VaultPauseChanged {
    pub paused: bool,
    pub approvals: Vec<Address>,
    pub governance_version: u64,
}

#[contractevent]
pub struct AllocationCreated {
    #[topic]
    pub allocation_id: u64,
    pub owner: Address,
    pub approver: Address,
    pub refund_address: Address,
    pub token: Address,
    pub per_payment_limit: i128,
    pub expires_at_ledger: u32,
    pub allowed_recipients: Vec<Address>,
}

#[contractevent]
pub struct FundsDeposited {
    #[topic]
    pub allocation_id: u64,
    pub from: Address,
    pub token: Address,
    pub amount: i128,
}

#[contractevent]
pub struct PaymentRequested {
    #[topic]
    pub payment_id: u64,
    pub allocation_id: u64,
    pub recipient: Address,
    pub amount: i128,
    pub reference: soroban_sdk::BytesN<32>,
}

#[contractevent]
pub struct PaymentApproved {
    #[topic]
    pub payment_id: u64,
    pub allocation_id: u64,
    pub approver: Address,
}

#[contractevent]
pub struct PaymentExecuted {
    #[topic]
    pub payment_id: u64,
    pub allocation_id: u64,
    pub recipient: Address,
    pub token: Address,
    pub amount: i128,
}

#[contractevent]
pub struct FundsReclaimed {
    #[topic]
    pub allocation_id: u64,
    pub refund_address: Address,
    pub token: Address,
    pub amount: i128,
}

#[contractevent]
pub struct TokenInterfaceValidated {
    #[topic]
    pub token: Address,
    pub decimals: u32,
}

#[contractevent]
pub struct AllocationExpiryObserved {
    #[topic]
    pub allocation_id: u64,
    pub expires_at_ledger: u32,
    pub observed_at_ledger: u32,
}

#[contractevent]
pub struct TokenPolicyChanged {
    #[topic]
    pub token: Address,
    pub allowed: bool,
    pub admin: Address,
}

/// Hash-chain head for a single allocation. Allocation ID 0 tracks global governance.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuditCheckpoint {
    pub sequence: u64,
    pub digest: BytesN<32>,
}

/// Versioned, indexer-friendly commitment emitted alongside legacy typed events.
/// The digest is SHA-256 over the canonical fields described in docs/events/v1.md.
#[contractevent]
pub struct AuditRecorded {
    #[topic]
    pub allocation_id: u64,
    #[topic]
    pub event_kind: u32,
    pub schema_version: u32,
    pub payment_id: u64,
    pub sequence: u64,
    pub ledger: u32,
    pub amount: i128,
    pub evidence_digest: BytesN<32>,
    pub previous_digest: BytesN<32>,
    pub digest: BytesN<32>,
}

#[contract]
pub struct StellocVault;

#[contractimpl]
impl StellocVault {
    pub fn initialize(env: Env, admin: Address) -> Result<(), Error> {
        if env.storage().instance().has(&DataKey::Admin) {
            return Err(Error::AlreadyInitialized);
        }
        admin.require_auth();
        env.storage().instance().set(&DataKey::Admin, &admin);
        env.storage()
            .instance()
            .set(&DataKey::NextPaymentId, &1_u64);
        Self::bump_instance_ttl(&env);
        Ok(())
    }

    /// Bootstrap cannot change token policy; a second independent signer must
    /// participate before privileged operations become possible.
    pub fn configure_governance(
        env: Env,
        signers: Vec<Address>,
        threshold: u32,
    ) -> Result<(), Error> {
        Self::bump_instance_ttl(&env);
        let bootstrap = Self::require_initialized(&env)?;
        if env.storage().instance().has(&DataKey::Governance) {
            return Err(Error::GovernanceAlreadyConfigured);
        }
        Self::validate_governance(&signers, threshold)?;
        if !signers.contains(&bootstrap) {
            return Err(Error::InvalidGovernance);
        }
        // Bootstrap is in the signer set, so the loop below authenticates it.
        for signer in signers.iter() {
            signer.require_auth();
        }
        env.storage().instance().set(
            &DataKey::Governance,
            &Governance {
                signers: signers.clone(),
                threshold,
                version: 1,
            },
        );
        GovernanceChanged {
            version: 1,
            signers,
            threshold,
        }
        .publish(&env);
        Self::record_audit(&env, 10, 0, 0, 0, &BytesN::from_array(&env, &ZERO_DIGEST))?;
        Ok(())
    }

    pub fn get_governance(env: Env) -> Result<Governance, Error> {
        Self::bump_instance_ttl(&env);
        Self::load_governance(&env)
    }

    pub fn rotate_governance(
        env: Env,
        signers: Vec<Address>,
        threshold: u32,
        approvals: Vec<Address>,
    ) -> Result<(), Error> {
        Self::bump_instance_ttl(&env);
        let previous = Self::authorize_quorum(&env, &approvals)?;
        Self::validate_governance(&signers, threshold)?;
        let version = previous
            .version
            .checked_add(1)
            .ok_or(Error::EpochOverflow)?;
        for signer in signers.iter() {
            if !approvals.contains(&signer) {
                signer.require_auth();
            }
        }
        env.storage().instance().set(
            &DataKey::Governance,
            &Governance {
                signers: signers.clone(),
                threshold,
                version,
            },
        );
        GovernanceChanged {
            version,
            signers,
            threshold,
        }
        .publish(&env);
        Self::record_audit(&env, 10, 0, 0, 0, &BytesN::from_array(&env, &ZERO_DIGEST))?;
        Ok(())
    }

    /// Both replacement actors consent. The previous actors cannot veto a
    /// quorum-authorized emergency rotation of compromised credentials.
    pub fn rotate_allocation_roles(
        env: Env,
        allocation_id: u64,
        new_owner: Address,
        new_approver: Address,
        approvals: Vec<Address>,
    ) -> Result<(), Error> {
        Self::bump_instance_ttl(&env);
        Self::authorize_quorum(&env, &approvals)?;
        let mut allocation = Self::get_allocation(env.clone(), allocation_id)?;
        if new_owner == new_approver
            || new_owner == env.current_contract_address()
            || new_approver == env.current_contract_address()
            || allocation.allowed_recipients.contains(&new_owner)
            || allocation.allowed_recipients.contains(&new_approver)
            || (allocation.owner == new_owner && allocation.approver == new_approver)
        {
            return Err(Error::RoleRotationInvalid);
        }
        let state = Self::allocation_state(&env, &allocation)?;
        if state == AllocationState::Closed || state == AllocationState::Refunded {
            return Err(Error::AllocationClosed);
        }
        new_owner.require_auth();
        new_approver.require_auth();
        let epoch = Self::role_epoch(&env, allocation_id)
            .checked_add(1)
            .ok_or(Error::EpochOverflow)?;
        let previous_owner = allocation.owner.clone();
        let previous_approver = allocation.approver.clone();
        // Old pending payments retain their original epochs and are revoked.
        // Release their aggregates once without iterating unbounded history.
        let mut accounting = Self::get_accounting(&env, allocation_id)?;
        accounting.reserved = 0;
        accounting.approved = 0;
        Self::put_accounting(&env, &allocation, &accounting)?;
        // A role rotation also replaces the default approval policy prospectively.
        let policy_key = DataKey::ApprovalPolicy(allocation_id);
        let previous_policy = Self::get_approval_policy(&env, &allocation)?;
        let next_version = previous_policy
            .version
            .checked_add(1)
            .ok_or(Error::EpochOverflow)?;
        env.storage().persistent().set(
            &policy_key,
            &ApprovalPolicy {
                approvers: Vec::from_array(&env, [new_approver.clone()]),
                threshold: 1,
                high_value_from: i128::MAX,
                high_value_delay: 0,
                version: next_version,
            },
        );
        Self::bump_persistent_ttl(&env, &policy_key);
        // Pending changes authorized before role replacement cannot be applied.
        env.storage()
            .persistent()
            .remove(&DataKey::ScheduledApprovalPolicy(allocation_id));
        env.storage()
            .persistent()
            .remove(&DataKey::ScheduledRecipients(allocation_id));
        allocation.owner = new_owner.clone();
        allocation.approver = new_approver.clone();
        let key = DataKey::RoleEpoch(allocation_id);
        env.storage().persistent().set(&key, &epoch);
        Self::bump_persistent_ttl(&env, &key);
        Self::put_allocation(&env, &allocation);
        AllocationRolesRotated {
            allocation_id,
            previous_owner,
            previous_approver,
            new_owner,
            new_approver,
            epoch,
        }
        .publish(&env);
        Self::record_audit(
            &env,
            11,
            allocation_id,
            0,
            0,
            &BytesN::from_array(&env, &ZERO_DIGEST),
        )?;
        Ok(())
    }

    pub fn pause_allocation(
        env: Env,
        allocation_id: u64,
        approvals: Vec<Address>,
    ) -> Result<(), Error> {
        Self::bump_instance_ttl(&env);
        Self::authorize_quorum(&env, &approvals)?;
        let allocation = Self::get_allocation(env.clone(), allocation_id)?;
        let current = Self::allocation_state(&env, &allocation)?;
        Self::transition_state(&env, allocation_id, current, AllocationState::Paused)
    }

    pub fn resume_allocation(
        env: Env,
        allocation_id: u64,
        approvals: Vec<Address>,
    ) -> Result<(), Error> {
        Self::bump_instance_ttl(&env);
        Self::authorize_quorum(&env, &approvals)?;
        let allocation = Self::get_allocation(env.clone(), allocation_id)?;
        let current = Self::allocation_state(&env, &allocation)?;
        let next = if allocation.balance > 0 {
            AllocationState::Active
        } else {
            AllocationState::Configured
        };
        Self::transition_state(&env, allocation_id, current, next)
    }

    pub fn get_allocation_state(env: Env, allocation_id: u64) -> Result<AllocationState, Error> {
        Self::bump_instance_ttl(&env);
        let allocation = Self::get_allocation(env.clone(), allocation_id)?;
        Self::allocation_state(&env, &allocation)
    }

    /// Anyone can materialize a time-triggered transition into contract events.
    pub fn sync_allocation_state(env: Env, allocation_id: u64) -> Result<AllocationState, Error> {
        Self::bump_instance_ttl(&env);
        let allocation = Self::get_allocation(env.clone(), allocation_id)?;
        let stored = Self::stored_state(&env, allocation_id)?;
        let current = Self::allocation_state(&env, &allocation)?;
        if stored != current {
            Self::transition_state(&env, allocation_id, stored, current)?;
        }
        Ok(current)
    }

    pub fn close_allocation(env: Env, allocation_id: u64) -> Result<(), Error> {
        Self::bump_instance_ttl(&env);
        let allocation = Self::get_allocation(env.clone(), allocation_id)?;
        if allocation.balance != 0 {
            return Err(Error::InsufficientAllocationBalance);
        }
        allocation.owner.require_auth();
        let stored = Self::stored_state(&env, allocation_id)?;
        let current = Self::allocation_state(&env, &allocation)?;
        if stored != current {
            Self::transition_state(&env, allocation_id, stored, current)?;
        }
        Self::transition_state(&env, allocation_id, current, AllocationState::Closed)
    }

    /// A globally paused vault blocks new obligations but never traps fixed-destination
    /// expired refunds. Any active governance quorum can pause or unpause.
    pub fn vault_paused(env: Env) -> bool {
        Self::bump_instance_ttl(&env);
        env.storage()
            .instance()
            .get(&DataKey::VaultPaused)
            .unwrap_or(false)
    }

    pub fn emergency_pause(env: Env, approvals: Vec<Address>) -> Result<(), Error> {
        Self::bump_instance_ttl(&env);
        let gov = Self::authorize_quorum(&env, &approvals)?;
        if Self::vault_paused(env.clone()) {
            return Err(Error::VaultAlreadyPaused);
        }
        env.storage().instance().set(&DataKey::VaultPaused, &true);
        VaultPauseChanged {
            paused: true,
            approvals,
            governance_version: gov.version,
        }
        .publish(&env);
        Self::record_audit(&env, 12, 0, 0, 0, &BytesN::from_array(&env, &ZERO_DIGEST))?;
        Ok(())
    }

    pub fn emergency_unpause(env: Env, approvals: Vec<Address>) -> Result<(), Error> {
        Self::bump_instance_ttl(&env);
        let gov = Self::authorize_quorum(&env, &approvals)?;
        if !Self::vault_paused(env.clone()) {
            return Err(Error::VaultNotPaused);
        }
        env.storage().instance().set(&DataKey::VaultPaused, &false);
        VaultPauseChanged {
            paused: false,
            approvals,
            governance_version: gov.version,
        }
        .publish(&env);
        Self::record_audit(&env, 12, 0, 0, 0, &BytesN::from_array(&env, &ZERO_DIGEST))?;
        Ok(())
    }

    /// The existing token-policy entry point cannot run without an earlier
    /// jointly authorized schedule that has completed its minimum delay.
    pub fn schedule_token_change(
        env: Env,
        token: Address,
        allowed: bool,
        approvals: Vec<Address>,
    ) -> Result<u32, Error> {
        Self::bump_instance_ttl(&env);
        Self::ensure_not_paused(&env)?;
        Self::authorize_quorum(&env, &approvals)?;
        let key = DataKey::ScheduledTokenChange(token.clone());
        if env.storage().persistent().has(&key) {
            return Err(Error::PolicyAlreadyScheduled);
        }
        let execute_at_ledger = Self::schedule_after(&env, MIN_GOVERNANCE_DELAY)?;
        env.storage().persistent().set(
            &key,
            &ScheduledTokenChange {
                allowed,
                execute_at_ledger,
            },
        );
        Self::bump_persistent_ttl(&env, &key);
        TokenChangeScheduled {
            token,
            allowed,
            execute_at_ledger,
        }
        .publish(&env);
        Self::record_audit(&env, 13, 0, 0, 0, &BytesN::from_array(&env, &ZERO_DIGEST))?;
        Ok(execute_at_ledger)
    }

    pub fn cancel_token_change(
        env: Env,
        token: Address,
        approvals: Vec<Address>,
    ) -> Result<(), Error> {
        Self::bump_instance_ttl(&env);
        Self::authorize_quorum(&env, &approvals)?;
        let key = DataKey::ScheduledTokenChange(token.clone());
        if !env.storage().persistent().has(&key) {
            return Err(Error::ChangeNotScheduled);
        }
        env.storage().persistent().remove(&key);
        TokenChangeCancelled { token }.publish(&env);
        Self::record_audit(&env, 14, 0, 0, 0, &BytesN::from_array(&env, &ZERO_DIGEST))?;
        Ok(())
    }

    pub fn schedule_recipient_change(
        env: Env,
        id: u64,
        recipients: Vec<Address>,
    ) -> Result<u32, Error> {
        Self::bump_instance_ttl(&env);
        Self::ensure_not_paused(&env)?;
        let allocation = Self::get_allocation(env.clone(), id)?;
        allocation.owner.require_auth();
        allocation.approver.require_auth();
        Self::validate_recipients(&env, &recipients, &allocation.owner, &allocation.approver)?;
        Self::ensure_no_reservations(&env, &allocation)?;
        if env.ledger().sequence() > allocation.expires_at_ledger {
            return Err(Error::AllocationExpired);
        }
        let key = DataKey::ScheduledRecipients(id);
        if env.storage().persistent().has(&key) {
            return Err(Error::PolicyAlreadyScheduled);
        }
        let execute_at_ledger = Self::schedule_after(&env, MIN_GOVERNANCE_DELAY)?;
        env.storage().persistent().set(
            &key,
            &ScheduledRecipientChange {
                recipients,
                execute_at_ledger,
            },
        );
        Self::bump_persistent_ttl(&env, &key);
        RecipientChangeScheduled {
            allocation_id: id,
            execute_at_ledger,
        }
        .publish(&env);
        Self::record_audit(&env, 15, id, 0, 0, &BytesN::from_array(&env, &ZERO_DIGEST))?;
        Ok(execute_at_ledger)
    }

    pub fn apply_recipient_change(env: Env, id: u64) -> Result<(), Error> {
        Self::bump_instance_ttl(&env);
        Self::ensure_not_paused(&env)?;
        let mut allocation = Self::get_allocation(env.clone(), id)?;
        allocation.owner.require_auth();
        allocation.approver.require_auth();
        Self::ensure_no_reservations(&env, &allocation)?;
        if env.ledger().sequence() > allocation.expires_at_ledger {
            return Err(Error::AllocationExpired);
        }
        let key = DataKey::ScheduledRecipients(id);
        let schedule: ScheduledRecipientChange = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(Error::ChangeNotScheduled)?;
        Self::require_ready(&env, schedule.execute_at_ledger)?;
        Self::validate_recipients(
            &env,
            &schedule.recipients,
            &allocation.owner,
            &allocation.approver,
        )?;
        let version_key = DataKey::RecipientPolicyVersion(id);
        let previous: u64 = env.storage().persistent().get(&version_key).unwrap_or(1);
        let version = previous.checked_add(1).ok_or(Error::ScheduleOverflow)?;
        allocation.allowed_recipients = schedule.recipients.clone();
        Self::put_allocation(&env, &allocation);
        env.storage().persistent().set(&version_key, &version);
        Self::bump_persistent_ttl(&env, &version_key);
        env.storage().persistent().remove(&key);
        RecipientsChanged {
            allocation_id: id,
            version,
            recipients: schedule.recipients,
        }
        .publish(&env);
        Self::record_audit(&env, 16, id, 0, 0, &BytesN::from_array(&env, &ZERO_DIGEST))?;
        Ok(())
    }

    /// Both existing independent actors may cancel a pending rule change.
    pub fn cancel_recipient_change(env: Env, id: u64) -> Result<(), Error> {
        Self::bump_instance_ttl(&env);
        let allocation = Self::get_allocation(env.clone(), id)?;
        allocation.owner.require_auth();
        allocation.approver.require_auth();
        let key = DataKey::ScheduledRecipients(id);
        if !env.storage().persistent().has(&key) {
            return Err(Error::ChangeNotScheduled);
        }
        env.storage().persistent().remove(&key);
        PolicyChangeCancelled {
            allocation_id: id,
            change_type: 1,
        }
        .publish(&env);
        Self::record_audit(&env, 17, id, 0, 0, &BytesN::from_array(&env, &ZERO_DIGEST))?;
        Ok(())
    }

    pub fn schedule_approval_policy(
        env: Env,
        id: u64,
        proposed: ApprovalPolicy,
    ) -> Result<u32, Error> {
        Self::bump_instance_ttl(&env);
        Self::ensure_not_paused(&env)?;
        let allocation = Self::get_allocation(env.clone(), id)?;
        allocation.owner.require_auth();
        allocation.approver.require_auth();
        Self::validate_approval_policy(&env, &allocation.owner, &proposed)?;
        if env.ledger().sequence() > allocation.expires_at_ledger {
            return Err(Error::AllocationExpired);
        }
        let key = DataKey::ScheduledApprovalPolicy(id);
        if env.storage().persistent().has(&key) {
            return Err(Error::PolicyAlreadyScheduled);
        }
        let execute_at_ledger = Self::schedule_after(&env, MIN_GOVERNANCE_DELAY)?;
        env.storage().persistent().set(
            &key,
            &ScheduledApprovalChange {
                policy: proposed,
                execute_at_ledger,
            },
        );
        Self::bump_persistent_ttl(&env, &key);
        ApprovalChangeScheduled {
            allocation_id: id,
            execute_at_ledger,
        }
        .publish(&env);
        Self::record_audit(&env, 18, id, 0, 0, &BytesN::from_array(&env, &ZERO_DIGEST))?;
        Ok(execute_at_ledger)
    }

    pub fn apply_approval_policy(env: Env, id: u64) -> Result<(), Error> {
        Self::bump_instance_ttl(&env);
        Self::ensure_not_paused(&env)?;
        let allocation = Self::get_allocation(env.clone(), id)?;
        allocation.owner.require_auth();
        allocation.approver.require_auth();
        if env.ledger().sequence() > allocation.expires_at_ledger {
            return Err(Error::AllocationExpired);
        }
        let key = DataKey::ScheduledApprovalPolicy(id);
        let scheduled: ScheduledApprovalChange = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(Error::ChangeNotScheduled)?;
        Self::require_ready(&env, scheduled.execute_at_ledger)?;
        let previous = Self::get_approval_policy(&env, &allocation)?;
        let next_version = previous
            .version
            .checked_add(1)
            .ok_or(Error::ScheduleOverflow)?;
        let mut policy = scheduled.policy;
        policy.version = next_version;
        Self::validate_approval_policy(&env, &allocation.owner, &policy)?;
        for signer in policy.approvers.iter() {
            if signer != allocation.approver {
                signer.require_auth();
            }
        }
        let policy_key = DataKey::ApprovalPolicy(id);
        env.storage().persistent().set(&policy_key, &policy);
        Self::bump_persistent_ttl(&env, &policy_key);
        env.storage().persistent().remove(&key);
        ApprovalPolicyChanged {
            allocation_id: id,
            version: next_version,
            threshold: policy.threshold,
            high_value_from: policy.high_value_from,
            high_value_delay: policy.high_value_delay,
        }
        .publish(&env);
        Self::record_audit(&env, 19, id, 0, 0, &BytesN::from_array(&env, &ZERO_DIGEST))?;
        Ok(())
    }

    pub fn cancel_approval_policy(env: Env, id: u64) -> Result<(), Error> {
        Self::bump_instance_ttl(&env);
        let allocation = Self::get_allocation(env.clone(), id)?;
        allocation.owner.require_auth();
        allocation.approver.require_auth();
        let key = DataKey::ScheduledApprovalPolicy(id);
        if !env.storage().persistent().has(&key) {
            return Err(Error::ChangeNotScheduled);
        }
        env.storage().persistent().remove(&key);
        PolicyChangeCancelled {
            allocation_id: id,
            change_type: 2,
        }
        .publish(&env);
        Self::record_audit(&env, 20, id, 0, 0, &BytesN::from_array(&env, &ZERO_DIGEST))?;
        Ok(())
    }

    pub fn get_allocation_accounting(env: Env, id: u64) -> Result<AllocationAccounting, Error> {
        Self::bump_instance_ttl(&env);
        let allocation = Self::get_allocation(env.clone(), id)?;
        let accounting = Self::get_accounting(&env, id)?;
        Self::check_accounting(&accounting, allocation.balance)?;
        Ok(accounting)
    }

    pub fn get_approval_policy_for(env: Env, id: u64) -> Result<ApprovalPolicy, Error> {
        Self::bump_instance_ttl(&env);
        let allocation = Self::get_allocation(env.clone(), id)?;
        Self::get_approval_policy(&env, &allocation)
    }

    pub fn get_payment_approvals(env: Env, id: u64) -> Result<PaymentApproval, Error> {
        Self::bump_instance_ttl(&env);
        Self::get_payment(env.clone(), id)?;
        Self::get_payment_approval(&env, id)
    }

    pub fn approve_payment_by(env: Env, payment_id: u64, approver: Address) -> Result<(), Error> {
        Self::approve_as(env, payment_id, approver)
    }

    /// An eligible approver may decline a request without spending any funds.
    /// Rejection permanently invalidates the payment ID and releases its reservation.
    pub fn reject_payment(env: Env, payment_id: u64, approver: Address) -> Result<(), Error> {
        Self::bump_instance_ttl(&env);
        let payment = Self::get_payment(env.clone(), payment_id)?;
        if payment.executed {
            return Err(Error::PaymentAlreadyExecuted);
        }
        Self::ensure_not_cancelled(&env, payment_id)?;
        let allocation = Self::get_allocation(env.clone(), payment.allocation_id)?;
        Self::check_payment_epoch(&env, &payment)?;
        if env.ledger().sequence() > allocation.expires_at_ledger {
            return Err(Error::AllocationExpired);
        }
        if approver == allocation.owner {
            return Err(Error::RequesterCannotApprove);
        }
        let snapshot = Self::get_payment_approval(&env, payment_id)?;
        if !snapshot.approvers.contains(&approver) {
            return Err(Error::ApproverNotAllowed);
        }
        approver.require_auth();
        let mut accounting = Self::get_accounting(&env, payment.allocation_id)?;
        accounting.reserved = accounting
            .reserved
            .checked_sub(payment.amount)
            .ok_or(Error::BudgetInvariantViolation)?;
        if payment.approved {
            accounting.approved = accounting
                .approved
                .checked_sub(payment.amount)
                .ok_or(Error::BudgetInvariantViolation)?;
        }
        Self::put_accounting(&env, &allocation, &accounting)?;
        let key = DataKey::RejectedPayment(payment_id);
        env.storage().persistent().set(&key, &true);
        Self::bump_persistent_ttl(&env, &key);
        PaymentRejectedEvent {
            payment_id,
            allocation_id: payment.allocation_id,
            rejected_by: approver,
            amount: payment.amount,
            reference: payment.reference.clone(),
        }
        .publish(&env);
        Self::record_audit(
            &env,
            9,
            payment.allocation_id,
            payment_id,
            payment.amount,
            &payment.reference,
        )?;
        Ok(())
    }

    pub fn cancel_payment(env: Env, payment_id: u64) -> Result<(), Error> {
        Self::bump_instance_ttl(&env);
        let payment = Self::get_payment(env.clone(), payment_id)?;
        if payment.executed {
            return Err(Error::PaymentAlreadyExecuted);
        }
        if env
            .storage()
            .persistent()
            .has(&DataKey::RejectedPayment(payment_id))
        {
            return Err(Error::PaymentRejected);
        }
        let allocation = Self::get_allocation(env.clone(), payment.allocation_id)?;
        allocation.owner.require_auth();
        Self::check_payment_epoch(&env, &payment)?;
        if env.ledger().sequence() > allocation.expires_at_ledger {
            return Err(Error::AllocationExpired);
        }
        let key = DataKey::CancelledPayment(payment_id);
        if env.storage().persistent().has(&key) {
            return Err(Error::PaymentAlreadyCancelled);
        }
        let mut accounting = Self::get_accounting(&env, payment.allocation_id)?;
        accounting.reserved = accounting
            .reserved
            .checked_sub(payment.amount)
            .ok_or(Error::BudgetInvariantViolation)?;
        if payment.approved {
            accounting.approved = accounting
                .approved
                .checked_sub(payment.amount)
                .ok_or(Error::BudgetInvariantViolation)?;
        }
        Self::put_accounting(&env, &allocation, &accounting)?;
        env.storage().persistent().set(&key, &true);
        Self::bump_persistent_ttl(&env, &key);
        PaymentCancelledEvent {
            payment_id,
            allocation_id: payment.allocation_id,
            amount: payment.amount,
        }
        .publish(&env);
        Self::record_audit(
            &env,
            6,
            payment.allocation_id,
            payment_id,
            payment.amount,
            &payment.reference,
        )?;
        Ok(())
    }

    pub fn set_token_allowed(
        env: Env,
        token: Address,
        allowed: bool,
        approvals: Vec<Address>,
    ) -> Result<(), Error> {
        Self::bump_instance_ttl(&env);
        Self::ensure_not_paused(&env)?;
        Self::authorize_quorum(&env, &approvals)?;
        let admin = approvals.get(0).ok_or(Error::InvalidGovernance)?;
        let schedule_key = DataKey::ScheduledTokenChange(token.clone());
        let scheduled: ScheduledTokenChange = env
            .storage()
            .persistent()
            .get(&schedule_key)
            .ok_or(Error::ChangeNotScheduled)?;
        if scheduled.allowed != allowed {
            return Err(Error::ChangeNotScheduled);
        }
        Self::require_ready(&env, scheduled.execute_at_ledger)?;
        // Failed interface checks must not consume the approved schedule.
        let checked_decimals = if allowed {
            Some(Self::validate_token_interface(&env, &token)?)
        } else {
            None
        };
        env.storage().persistent().remove(&schedule_key);
        let key = DataKey::AllowedToken(token.clone());
        let decimals_key = DataKey::TokenDecimals(token.clone());
        if let Some(decimals) = checked_decimals {
            env.storage().persistent().set(&decimals_key, &decimals);
            Self::bump_persistent_ttl(&env, &decimals_key);
            env.storage().persistent().set(&key, &true);
            Self::bump_persistent_ttl(&env, &key);
            TokenInterfaceValidated {
                token: token.clone(),
                decimals,
            }
            .publish(&env);
        } else {
            env.storage().persistent().remove(&key);
            env.storage().persistent().remove(&decimals_key);
        }
        TokenPolicyChanged {
            token,
            allowed,
            admin,
        }
        .publish(&env);
        Self::record_audit(&env, 21, 0, 0, 0, &BytesN::from_array(&env, &ZERO_DIGEST))?;
        Ok(())
    }

    pub fn is_token_allowed(env: Env, token: Address) -> bool {
        Self::bump_instance_ttl(&env);
        Self::token_is_allowed(&env, &token)
    }

    pub fn get_token_decimals(env: Env, token: Address) -> Result<u32, Error> {
        Self::bump_instance_ttl(&env);
        if !Self::token_is_allowed(&env, &token) {
            return Err(Error::TokenNotAllowed);
        }
        let key = DataKey::TokenDecimals(token);
        let decimals = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(Error::IncompatibleToken)?;
        Self::bump_persistent_ttl(&env, &key);
        Ok(decimals)
    }

    pub fn create_allocation(env: Env, policy: AllocationPolicy) -> Result<(), Error> {
        Self::bump_instance_ttl(&env);
        Self::require_initialized(&env)?;
        Self::ensure_not_paused(&env)?;
        policy.owner.require_auth();
        if env
            .storage()
            .persistent()
            .has(&DataKey::Allocation(policy.id))
        {
            return Err(Error::AllocationAlreadyExists);
        }
        if policy.per_payment_limit <= 0 {
            return Err(Error::InvalidAmount);
        }
        if policy.expires_at_ledger <= env.ledger().sequence()
            || policy.expires_at_ledger == u32::MAX
        {
            // An expiry at MAX can never be followed by a refundable ledger.
            return Err(Error::ExpiryNotInFuture);
        }
        if policy.refund_address == env.current_contract_address() {
            return Err(Error::InvalidRefundDestination);
        }
        if policy.owner == policy.approver {
            return Err(Error::ApproverMustDifferFromOwner);
        }
        if policy.owner == env.current_contract_address()
            || policy.approver == env.current_contract_address()
        {
            return Err(Error::InvalidApprovalPolicy);
        }
        Self::validate_recipients(
            &env,
            &policy.allowed_recipients,
            &policy.owner,
            &policy.approver,
        )?;
        if !Self::token_is_allowed(&env, &policy.token) {
            return Err(Error::TokenNotAllowed);
        }
        Self::ensure_recorded_token_compatibility(&env, &policy.token)?;

        let allocation = Allocation {
            id: policy.id,
            owner: policy.owner.clone(),
            approver: policy.approver.clone(),
            refund_address: policy.refund_address.clone(),
            token: policy.token.clone(),
            balance: 0,
            per_payment_limit: policy.per_payment_limit,
            expires_at_ledger: policy.expires_at_ledger,
            allowed_recipients: policy.allowed_recipients.clone(),
        };
        Self::put_allocation(&env, &allocation);
        let epoch_key = DataKey::RoleEpoch(policy.id);
        env.storage().persistent().set(&epoch_key, &0_u64);
        Self::bump_persistent_ttl(&env, &epoch_key);
        let state_key = DataKey::AllocationState(policy.id);
        env.storage()
            .persistent()
            .set(&state_key, &AllocationState::Created);
        Self::bump_persistent_ttl(&env, &state_key);
        Self::put_accounting(
            &env,
            &allocation,
            &AllocationAccounting {
                funded: 0,
                reserved: 0,
                approved: 0,
                spent: 0,
                refunded: 0,
            },
        )?;
        let policy_key = DataKey::ApprovalPolicy(policy.id);
        env.storage().persistent().set(
            &policy_key,
            &ApprovalPolicy {
                approvers: Vec::from_array(&env, [policy.approver.clone()]),
                threshold: 1,
                high_value_from: i128::MAX,
                high_value_delay: 0,
                version: 1,
            },
        );
        Self::bump_persistent_ttl(&env, &policy_key);
        let recipient_version_key = DataKey::RecipientPolicyVersion(policy.id);
        env.storage()
            .persistent()
            .set(&recipient_version_key, &1_u64);
        Self::bump_persistent_ttl(&env, &recipient_version_key);
        AllocationCreated {
            allocation_id: policy.id,
            owner: policy.owner,
            approver: policy.approver,
            refund_address: policy.refund_address,
            token: policy.token,
            per_payment_limit: policy.per_payment_limit,
            expires_at_ledger: policy.expires_at_ledger,
            allowed_recipients: policy.allowed_recipients,
        }
        .publish(&env);
        Self::record_audit(
            &env,
            1,
            policy.id,
            0,
            0,
            &BytesN::from_array(&env, &ZERO_DIGEST),
        )?;
        Self::transition_state(
            &env,
            policy.id,
            AllocationState::Created,
            AllocationState::Configured,
        )?;
        Ok(())
    }

    pub fn deposit(env: Env, allocation_id: u64, from: Address, amount: i128) -> Result<(), Error> {
        Self::bump_instance_ttl(&env);
        Self::ensure_not_paused(&env)?;
        let mut allocation = Self::get_allocation(env.clone(), allocation_id)?;
        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        Self::ensure_live(&env, &allocation)?;
        if from == env.current_contract_address() {
            return Err(Error::InvalidFundingSource);
        }
        if !Self::token_is_allowed(&env, &allocation.token) {
            return Err(Error::TokenNotAllowed);
        }
        Self::ensure_recorded_token_compatibility(&env, &allocation.token)?;
        let updated_balance = allocation
            .balance
            .checked_add(amount)
            .ok_or(Error::InvalidAmount)?;
        let mut accounting = Self::get_accounting(&env, allocation_id)?;
        accounting.funded = accounting
            .funded
            .checked_add(amount)
            .ok_or(Error::InvalidAmount)?;
        from.require_auth();
        allocation.balance = updated_balance;
        Self::put_accounting(&env, &allocation, &accounting)?;
        Self::put_allocation(&env, &allocation);
        let current = Self::allocation_state(&env, &allocation)?;
        if current == AllocationState::Configured {
            Self::transition_state(&env, allocation_id, current, AllocationState::Funded)?;
            Self::transition_state(
                &env,
                allocation_id,
                AllocationState::Funded,
                AllocationState::Active,
            )?;
        }
        let contract_address = env.current_contract_address();
        let token_client = token::Client::new(&env, &allocation.token);
        let vault_balance_before = token_client.balance(&contract_address);
        token_client.transfer(&from, &contract_address, &amount);
        let vault_balance_after = token_client.balance(&contract_address);
        if vault_balance_after.checked_sub(vault_balance_before) != Some(amount) {
            soroban_sdk::panic_with_error!(&env, Error::UnexpectedTokenBalance);
        }
        FundsDeposited {
            allocation_id,
            from,
            token: allocation.token,
            amount,
        }
        .publish(&env);
        Self::record_audit(
            &env,
            2,
            allocation_id,
            0,
            amount,
            &BytesN::from_array(&env, &ZERO_DIGEST),
        )?;
        Ok(())
    }

    pub fn request_payment(
        env: Env,
        allocation_id: u64,
        recipient: Address,
        amount: i128,
        reference: soroban_sdk::BytesN<32>,
    ) -> Result<u64, Error> {
        Self::bump_instance_ttl(&env);
        Self::ensure_not_paused(&env)?;
        let allocation = Self::get_allocation(env.clone(), allocation_id)?;
        allocation.owner.require_auth();
        Self::ensure_live(&env, &allocation)?;
        Self::validate_payment(&env, &allocation, &recipient, amount, true)?;
        if reference == BytesN::from_array(&env, &ZERO_DIGEST) {
            return Err(Error::InvalidEvidenceDigest);
        }

        let payment_id = env
            .storage()
            .instance()
            .get(&DataKey::NextPaymentId)
            .unwrap_or(1_u64);
        let next_payment_id = payment_id.checked_add(1).ok_or(Error::PaymentIdOverflow)?;
        let payment = Payment {
            id: payment_id,
            allocation_id,
            recipient: recipient.clone(),
            amount,
            reference: reference.clone(),
            approved: false,
            executed: false,
        };
        let mut accounting = Self::get_accounting(&env, allocation_id)?;
        accounting.reserved = accounting
            .reserved
            .checked_add(amount)
            .ok_or(Error::BudgetInvariantViolation)?;
        Self::put_accounting(&env, &allocation, &accounting)?;
        let policy = Self::get_approval_policy(&env, &allocation)?;
        let ready_at_ledger = if amount >= policy.high_value_from && policy.high_value_delay > 0 {
            Self::schedule_after(&env, policy.high_value_delay)?
        } else {
            env.ledger().sequence()
        };
        Self::put_payment_approval(
            &env,
            payment_id,
            &PaymentApproval {
                approvers: policy.approvers,
                threshold: policy.threshold,
                approved_by: Vec::new(&env),
                ready_at_ledger,
                policy_version: policy.version,
            },
        );
        Self::put_payment(&env, &payment);
        let payment_epoch_key = DataKey::PaymentEpoch(payment_id);
        env.storage()
            .persistent()
            .set(&payment_epoch_key, &Self::role_epoch(&env, allocation_id));
        Self::bump_persistent_ttl(&env, &payment_epoch_key);
        env.storage()
            .instance()
            .set(&DataKey::NextPaymentId, &next_payment_id);
        PaymentRequested {
            payment_id,
            allocation_id,
            recipient,
            amount,
            reference: reference.clone(),
        }
        .publish(&env);
        Self::record_audit(&env, 3, allocation_id, payment_id, amount, &reference)?;
        Ok(payment_id)
    }

    /// Compatibility helper for single-approver allocations. Multi-party
    /// approvals use approve_payment_by with an explicit signer.
    pub fn approve_payment(env: Env, payment_id: u64) -> Result<(), Error> {
        let payment = Self::get_payment(env.clone(), payment_id)?;
        let allocation = Self::get_allocation(env.clone(), payment.allocation_id)?;
        Self::approve_as(env, payment_id, allocation.approver)
    }

    pub fn execute_payment(env: Env, payment_id: u64) -> Result<(), Error> {
        Self::bump_instance_ttl(&env);
        Self::ensure_not_paused(&env)?;
        let mut payment = Self::get_payment(env.clone(), payment_id)?;
        Self::ensure_not_cancelled(&env, payment_id)?;
        if payment.executed {
            return Err(Error::PaymentAlreadyExecuted);
        }
        if !payment.approved {
            return Err(Error::PaymentNotApproved);
        }
        let mut allocation = Self::get_allocation(env.clone(), payment.allocation_id)?;
        Self::check_payment_epoch(&env, &payment)?;
        let snapshot = Self::get_payment_approval(&env, payment_id)?;
        if env.ledger().sequence() < snapshot.ready_at_ledger {
            return Err(Error::PaymentTimelocked);
        }
        Self::validate_payment(&env, &allocation, &payment.recipient, payment.amount, false)?;
        let mut accounting = Self::get_accounting(&env, payment.allocation_id)?;
        accounting.reserved = accounting
            .reserved
            .checked_sub(payment.amount)
            .ok_or(Error::BudgetInvariantViolation)?;
        accounting.approved = accounting
            .approved
            .checked_sub(payment.amount)
            .ok_or(Error::BudgetInvariantViolation)?;
        accounting.spent = accounting
            .spent
            .checked_add(payment.amount)
            .ok_or(Error::BudgetInvariantViolation)?;

        allocation.balance = allocation
            .balance
            .checked_sub(payment.amount)
            .ok_or(Error::InsufficientAllocationBalance)?;
        payment.executed = true;
        Self::put_accounting(&env, &allocation, &accounting)?;
        Self::put_allocation(&env, &allocation);
        Self::put_payment(&env, &payment);
        let contract_address = env.current_contract_address();
        let token_client = token::Client::new(&env, &allocation.token);
        let vault_before = token_client.balance(&contract_address);
        let recipient_before = token_client.balance(&payment.recipient);
        token_client.transfer(&contract_address, &payment.recipient, &payment.amount);
        let vault_after = token_client.balance(&contract_address);
        let recipient_after = token_client.balance(&payment.recipient);
        if vault_before.checked_sub(vault_after) != Some(payment.amount)
            || recipient_after.checked_sub(recipient_before) != Some(payment.amount)
        {
            soroban_sdk::panic_with_error!(&env, Error::UnexpectedTokenBalance);
        }
        PaymentExecuted {
            payment_id,
            allocation_id: payment.allocation_id,
            recipient: payment.recipient,
            token: allocation.token,
            amount: payment.amount,
        }
        .publish(&env);
        Self::record_audit(
            &env,
            5,
            payment.allocation_id,
            payment_id,
            payment.amount,
            &payment.reference,
        )?;
        Ok(())
    }

    pub fn reclaim_expired(env: Env, allocation_id: u64) -> Result<i128, Error> {
        Self::bump_instance_ttl(&env);
        let mut allocation = Self::get_allocation(env.clone(), allocation_id)?;
        if env.ledger().sequence() <= allocation.expires_at_ledger {
            return Err(Error::AllocationNotExpired);
        }
        if allocation.balance <= 0 {
            return Err(Error::NoFundsToReclaim);
        }

        let stored = Self::stored_state(&env, allocation_id)?;
        if stored != AllocationState::Expired {
            Self::transition_state(&env, allocation_id, stored, AllocationState::Expired)?;
        }
        let amount = allocation.balance;
        let mut accounting = Self::get_accounting(&env, allocation_id)?;
        accounting.refunded = accounting
            .refunded
            .checked_add(amount)
            .ok_or(Error::BudgetInvariantViolation)?;
        // Every outstanding request is now time-expired and its reservation
        // can be released without iterating over unbounded payment history.
        accounting.reserved = 0;
        accounting.approved = 0;
        allocation.balance = 0;
        Self::put_accounting(&env, &allocation, &accounting)?;
        Self::put_allocation(&env, &allocation);
        Self::transition_state(
            &env,
            allocation_id,
            AllocationState::Expired,
            AllocationState::Refunded,
        )?;
        let contract_address = env.current_contract_address();
        let token_client = token::Client::new(&env, &allocation.token);
        let vault_before = token_client.balance(&contract_address);
        let refund_before = token_client.balance(&allocation.refund_address);
        token_client.transfer(&contract_address, &allocation.refund_address, &amount);
        let vault_after = token_client.balance(&contract_address);
        let refund_after = token_client.balance(&allocation.refund_address);
        if vault_before.checked_sub(vault_after) != Some(amount)
            || refund_after.checked_sub(refund_before) != Some(amount)
        {
            soroban_sdk::panic_with_error!(&env, Error::UnexpectedTokenBalance);
        }
        FundsReclaimed {
            allocation_id,
            refund_address: allocation.refund_address,
            token: allocation.token,
            amount,
        }
        .publish(&env);
        Self::record_audit(
            &env,
            7,
            allocation_id,
            0,
            amount,
            &BytesN::from_array(&env, &ZERO_DIGEST),
        )?;
        Ok(amount)
    }

    pub fn get_allocation(env: Env, id: u64) -> Result<Allocation, Error> {
        Self::bump_instance_ttl(&env);
        let key = DataKey::Allocation(id);
        let allocation = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(Error::AllocationNotFound)?;
        Self::bump_persistent_ttl(&env, &key);
        Ok(allocation)
    }

    pub fn get_payment(env: Env, id: u64) -> Result<Payment, Error> {
        Self::bump_instance_ttl(&env);
        let key = DataKey::Payment(id);
        let payment = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(Error::PaymentNotFound)?;
        Self::bump_persistent_ttl(&env, &key);
        Ok(payment)
    }

    /// Returns the latest audit commitment for an allocation (0 for governance).
    /// A zero sequence and digest means there are no recorded audit actions.
    pub fn get_audit_checkpoint(env: Env, allocation_id: u64) -> AuditCheckpoint {
        Self::bump_instance_ttl(&env);
        let key = DataKey::AuditCheckpoint(allocation_id);
        let checkpoint = env
            .storage()
            .persistent()
            .get(&key)
            .unwrap_or(AuditCheckpoint {
                sequence: 0,
                digest: BytesN::from_array(&env, &ZERO_DIGEST),
            });
        if env.storage().persistent().has(&key) {
            Self::bump_persistent_ttl(&env, &key);
        }
        checkpoint
    }

    /// Append a domain-separated, monotonically chained audit commitment.
    /// Canonical bytes: UTF-8 domain | u32 version | u64 allocation | u64 payment
    /// | u32 kind | u64 sequence | u32 ledger | i128 amount
    /// | bytes32 evidence | bytes32 previous.
    fn record_audit(
        env: &Env,
        event_kind: u32,
        allocation_id: u64,
        payment_id: u64,
        amount: i128,
        evidence_digest: &BytesN<32>,
    ) -> Result<(), Error> {
        let key = DataKey::AuditCheckpoint(allocation_id);
        let previous: AuditCheckpoint =
            env.storage()
                .persistent()
                .get(&key)
                .unwrap_or(AuditCheckpoint {
                    sequence: 0,
                    digest: BytesN::from_array(env, &ZERO_DIGEST),
                });
        let sequence = previous
            .sequence
            .checked_add(1)
            .ok_or(Error::AuditSequenceOverflow)?;
        let ledger = env.ledger().sequence();
        let mut bytes = Bytes::new(env);
        bytes.extend_from_slice(AUDIT_DOMAIN);
        bytes.extend_from_array(&AUDIT_SCHEMA_VERSION.to_be_bytes());
        bytes.extend_from_array(&allocation_id.to_be_bytes());
        bytes.extend_from_array(&payment_id.to_be_bytes());
        bytes.extend_from_array(&event_kind.to_be_bytes());
        bytes.extend_from_array(&sequence.to_be_bytes());
        bytes.extend_from_array(&ledger.to_be_bytes());
        bytes.extend_from_array(&amount.to_be_bytes());
        bytes.extend_from_array(&evidence_digest.to_array());
        bytes.extend_from_array(&previous.digest.to_array());
        let digest = env.crypto().sha256(&bytes).to_bytes();
        env.storage().persistent().set(
            &key,
            &AuditCheckpoint {
                sequence,
                digest: digest.clone(),
            },
        );
        Self::bump_persistent_ttl(env, &key);
        AuditRecorded {
            allocation_id,
            event_kind,
            schema_version: AUDIT_SCHEMA_VERSION,
            payment_id,
            sequence,
            ledger,
            amount,
            evidence_digest: evidence_digest.clone(),
            previous_digest: previous.digest,
            digest,
        }
        .publish(env);
        Ok(())
    }

    fn ensure_not_paused(env: &Env) -> Result<(), Error> {
        if env
            .storage()
            .instance()
            .get::<_, bool>(&DataKey::VaultPaused)
            .unwrap_or(false)
        {
            return Err(Error::VaultPaused);
        }
        Ok(())
    }

    fn schedule_after(env: &Env, delay: u32) -> Result<u32, Error> {
        env.ledger()
            .sequence()
            .checked_add(delay)
            .ok_or(Error::ScheduleOverflow)
    }

    fn require_ready(env: &Env, ledger: u32) -> Result<(), Error> {
        if env.ledger().sequence() < ledger {
            return Err(Error::ChangeTimelocked);
        }
        Ok(())
    }

    fn validate_recipients(
        env: &Env,
        recipients: &Vec<Address>,
        owner: &Address,
        approver: &Address,
    ) -> Result<(), Error> {
        if recipients.is_empty() {
            return Err(Error::NoAllowedRecipients);
        }
        if recipients.len() > MAX_ALLOWED_RECIPIENTS {
            return Err(Error::TooManyAllowedRecipients);
        }
        for i in 0..recipients.len() {
            let recipient = recipients.get(i).ok_or(Error::InvalidRecipient)?;
            if recipient == *owner
                || recipient == *approver
                || recipient == env.current_contract_address()
            {
                return Err(Error::InvalidRecipient);
            }
            for j in (i + 1)..recipients.len() {
                if recipients.get(j) == Some(recipient.clone()) {
                    return Err(Error::DuplicateRecipient);
                }
            }
        }
        Ok(())
    }

    fn validate_approval_policy(
        env: &Env,
        owner: &Address,
        policy: &ApprovalPolicy,
    ) -> Result<(), Error> {
        if policy.approvers.is_empty()
            || policy.approvers.len() > MAX_APPROVERS
            || policy.threshold == 0
            || policy.threshold > policy.approvers.len()
            || policy.high_value_from <= 0
        {
            return Err(Error::InvalidApprovalPolicy);
        }
        if policy.high_value_from != i128::MAX && policy.high_value_delay < MIN_HIGH_VALUE_DELAY {
            return Err(Error::InvalidApprovalPolicy);
        }
        if policy.high_value_from == i128::MAX && policy.high_value_delay != 0 {
            return Err(Error::InvalidApprovalPolicy);
        }
        for i in 0..policy.approvers.len() {
            let signer = policy
                .approvers
                .get(i)
                .ok_or(Error::InvalidApprovalPolicy)?;
            if signer == *owner {
                return Err(Error::RequesterCannotApprove);
            }
            if signer == env.current_contract_address() {
                return Err(Error::InvalidApprovalPolicy);
            }
            for j in (i + 1)..policy.approvers.len() {
                if policy.approvers.get(j) == Some(signer.clone()) {
                    return Err(Error::DuplicateApproval);
                }
            }
        }
        Ok(())
    }

    fn get_approval_policy(env: &Env, allocation: &Allocation) -> Result<ApprovalPolicy, Error> {
        let key = DataKey::ApprovalPolicy(allocation.id);
        let policy = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(Error::InvalidApprovalPolicy)?;
        Self::bump_persistent_ttl(env, &key);
        Ok(policy)
    }

    fn get_payment_approval(env: &Env, id: u64) -> Result<PaymentApproval, Error> {
        let key = DataKey::PaymentApproval(id);
        let snapshot = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(Error::ApprovalSnapshotNotFound)?;
        Self::bump_persistent_ttl(env, &key);
        Ok(snapshot)
    }

    fn put_payment_approval(env: &Env, id: u64, snapshot: &PaymentApproval) {
        let key = DataKey::PaymentApproval(id);
        env.storage().persistent().set(&key, snapshot);
        Self::bump_persistent_ttl(env, &key);
    }

    fn ensure_not_cancelled(env: &Env, id: u64) -> Result<(), Error> {
        let key = DataKey::CancelledPayment(id);
        if env.storage().persistent().has(&key) {
            Self::bump_persistent_ttl(env, &key);
            return Err(Error::PaymentCancelled);
        }
        let rejected_key = DataKey::RejectedPayment(id);
        if env.storage().persistent().has(&rejected_key) {
            Self::bump_persistent_ttl(env, &rejected_key);
            return Err(Error::PaymentRejected);
        }
        Ok(())
    }

    fn get_accounting(env: &Env, id: u64) -> Result<AllocationAccounting, Error> {
        let key = DataKey::Accounting(id);
        let record = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(Error::BudgetInvariantViolation)?;
        Self::bump_persistent_ttl(env, &key);
        Ok(record)
    }

    fn check_accounting(a: &AllocationAccounting, balance: i128) -> Result<(), Error> {
        if a.funded < 0
            || a.spent < 0
            || a.refunded < 0
            || a.reserved < 0
            || a.approved < 0
            || a.approved > a.reserved
            || a.reserved > balance
            || a.funded
                .checked_sub(a.spent)
                .and_then(|v| v.checked_sub(a.refunded))
                != Some(balance)
        {
            return Err(Error::BudgetInvariantViolation);
        }
        Ok(())
    }

    fn put_accounting(
        env: &Env,
        allocation: &Allocation,
        a: &AllocationAccounting,
    ) -> Result<(), Error> {
        Self::check_accounting(a, allocation.balance)?;
        let key = DataKey::Accounting(allocation.id);
        env.storage().persistent().set(&key, a);
        Self::bump_persistent_ttl(env, &key);
        Ok(())
    }

    fn ensure_no_reservations(env: &Env, allocation: &Allocation) -> Result<(), Error> {
        let accounting = Self::get_accounting(env, allocation.id)?;
        if accounting.reserved != 0 {
            return Err(Error::ReservationsOutstanding);
        }
        Ok(())
    }

    fn approve_as(env: Env, payment_id: u64, approver: Address) -> Result<(), Error> {
        Self::bump_instance_ttl(&env);
        Self::ensure_not_paused(&env)?;
        let mut payment = Self::get_payment(env.clone(), payment_id)?;
        Self::ensure_not_cancelled(&env, payment_id)?;
        if payment.executed || payment.approved {
            return Err(Error::PaymentAlreadyApproved);
        }
        let allocation = Self::get_allocation(env.clone(), payment.allocation_id)?;
        Self::ensure_live(&env, &allocation)?;
        Self::check_payment_epoch(&env, &payment)?;
        if approver == allocation.owner {
            return Err(Error::RequesterCannotApprove);
        }
        let mut snapshot = Self::get_payment_approval(&env, payment_id)?;
        if !snapshot.approvers.contains(&approver) {
            return Err(Error::ApproverNotAllowed);
        }
        if snapshot.approved_by.contains(&approver) {
            return Err(Error::DuplicateApproval);
        }
        approver.require_auth();
        snapshot.approved_by.push_back(approver.clone());
        if snapshot.approved_by.len() >= snapshot.threshold {
            let mut accounting = Self::get_accounting(&env, payment.allocation_id)?;
            accounting.approved = accounting
                .approved
                .checked_add(payment.amount)
                .ok_or(Error::BudgetInvariantViolation)?;
            Self::put_accounting(&env, &allocation, &accounting)?;
            payment.approved = true;
            Self::put_payment(&env, &payment);
            PaymentApproved {
                payment_id,
                allocation_id: payment.allocation_id,
                approver: approver.clone(),
            }
            .publish(&env);
        }
        PaymentApprovalRecorded {
            payment_id,
            approver,
            count: snapshot.approved_by.len(),
            threshold: snapshot.threshold,
        }
        .publish(&env);
        Self::record_audit(
            &env,
            4,
            payment.allocation_id,
            payment_id,
            payment.amount,
            &payment.reference,
        )?;
        Self::put_payment_approval(&env, payment_id, &snapshot);
        Ok(())
    }

    fn validate_governance(signers: &Vec<Address>, threshold: u32) -> Result<(), Error> {
        if signers.len() < 2
            || signers.len() > MAX_GOVERNANCE_SIGNERS
            || threshold < 2
            || threshold > signers.len()
        {
            return Err(Error::InvalidGovernance);
        }
        for i in 0..signers.len() {
            let signer = signers.get(i).ok_or(Error::InvalidGovernance)?;
            for j in (i + 1)..signers.len() {
                if signers.get(j) == Some(signer.clone()) {
                    return Err(Error::InvalidGovernance);
                }
            }
        }
        Ok(())
    }

    fn load_governance(env: &Env) -> Result<Governance, Error> {
        env.storage()
            .instance()
            .get(&DataKey::Governance)
            .ok_or(Error::GovernanceNotConfigured)
    }

    fn authorize_quorum(env: &Env, approvals: &Vec<Address>) -> Result<Governance, Error> {
        let governance = Self::load_governance(env)?;
        if approvals.len() < governance.threshold || approvals.len() > governance.signers.len() {
            return Err(Error::InsufficientGovernanceApprovals);
        }
        for i in 0..approvals.len() {
            let signer = approvals.get(i).ok_or(Error::InvalidGovernance)?;
            if !governance.signers.contains(&signer) {
                return Err(Error::UnauthorizedGovernanceSigner);
            }
            for j in (i + 1)..approvals.len() {
                if approvals.get(j) == Some(signer.clone()) {
                    return Err(Error::InvalidGovernance);
                }
            }
            signer.require_auth();
        }
        Ok(governance)
    }

    fn stored_state(env: &Env, allocation_id: u64) -> Result<AllocationState, Error> {
        let key = DataKey::AllocationState(allocation_id);
        let state = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(Error::AllocationNotFound)?;
        Self::bump_persistent_ttl(env, &key);
        Ok(state)
    }

    fn allocation_state(env: &Env, allocation: &Allocation) -> Result<AllocationState, Error> {
        let state = Self::stored_state(env, allocation.id)?;
        if env.ledger().sequence() > allocation.expires_at_ledger
            && state != AllocationState::Closed
            && state != AllocationState::Refunded
        {
            Ok(AllocationState::Expired)
        } else {
            Ok(state)
        }
    }

    fn can_transition(from: AllocationState, to: AllocationState) -> bool {
        matches!(
            (from, to),
            (AllocationState::Created, AllocationState::Configured)
                | (AllocationState::Configured, AllocationState::Funded)
                | (AllocationState::Funded, AllocationState::Active)
                | (AllocationState::Configured, AllocationState::Paused)
                | (AllocationState::Funded, AllocationState::Paused)
                | (AllocationState::Active, AllocationState::Paused)
                | (AllocationState::Paused, AllocationState::Configured)
                | (AllocationState::Paused, AllocationState::Active)
                | (AllocationState::Configured, AllocationState::Expired)
                | (AllocationState::Funded, AllocationState::Expired)
                | (AllocationState::Active, AllocationState::Expired)
                | (AllocationState::Paused, AllocationState::Expired)
                | (AllocationState::Expired, AllocationState::Refunded)
                | (AllocationState::Configured, AllocationState::Closed)
                | (AllocationState::Active, AllocationState::Closed)
                | (AllocationState::Expired, AllocationState::Closed)
        )
    }

    fn transition_state(
        env: &Env,
        id: u64,
        previous: AllocationState,
        current: AllocationState,
    ) -> Result<(), Error> {
        if !Self::can_transition(previous, current) || Self::stored_state(env, id)? != previous {
            return Err(Error::InvalidStateTransition);
        }
        let key = DataKey::AllocationState(id);
        env.storage().persistent().set(&key, &current);
        Self::bump_persistent_ttl(env, &key);
        AllocationStateChanged {
            allocation_id: id,
            previous,
            current,
        }
        .publish(env);
        Self::record_audit(env, 8, id, 0, 0, &BytesN::from_array(env, &ZERO_DIGEST))?;
        if current == AllocationState::Expired {
            let allocation = Self::get_allocation(env.clone(), id)?;
            AllocationExpiryObserved {
                allocation_id: id,
                expires_at_ledger: allocation.expires_at_ledger,
                observed_at_ledger: env.ledger().sequence(),
            }
            .publish(env);
        }
        Ok(())
    }

    fn ensure_live(env: &Env, allocation: &Allocation) -> Result<(), Error> {
        match Self::allocation_state(env, allocation)? {
            AllocationState::Configured | AllocationState::Funded | AllocationState::Active => {
                Ok(())
            }
            AllocationState::Paused => Err(Error::AllocationPaused),
            AllocationState::Expired => Err(Error::AllocationExpired),
            _ => Err(Error::AllocationClosed),
        }
    }

    fn role_epoch(env: &Env, id: u64) -> u64 {
        let key = DataKey::RoleEpoch(id);
        let epoch = env.storage().persistent().get(&key).unwrap_or(0_u64);
        if env.storage().persistent().has(&key) {
            Self::bump_persistent_ttl(env, &key);
        }
        epoch
    }

    fn check_payment_epoch(env: &Env, payment: &Payment) -> Result<(), Error> {
        let key = DataKey::PaymentEpoch(payment.id);
        let assigned_epoch = env
            .storage()
            .persistent()
            .get::<_, u64>(&key)
            .ok_or(Error::PaymentRevoked)?;
        Self::bump_persistent_ttl(env, &key);
        if assigned_epoch != Self::role_epoch(env, payment.allocation_id) {
            return Err(Error::PaymentRevoked);
        }
        Ok(())
    }

    fn require_initialized(env: &Env) -> Result<Address, Error> {
        env.storage()
            .instance()
            .get(&DataKey::Admin)
            .ok_or(Error::NotInitialized)
    }

    fn validate_payment(
        env: &Env,
        allocation: &Allocation,
        recipient: &Address,
        amount: i128,
        new_reservation: bool,
    ) -> Result<(), Error> {
        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        Self::ensure_live(env, allocation)?;
        if amount > allocation.per_payment_limit {
            return Err(Error::PaymentLimitExceeded);
        }
        let accounting = Self::get_accounting(env, allocation.id)?;
        Self::check_accounting(&accounting, allocation.balance)?;
        let spendable = if new_reservation {
            allocation
                .balance
                .checked_sub(accounting.reserved)
                .ok_or(Error::BudgetInvariantViolation)?
        } else {
            if accounting.reserved < amount {
                return Err(Error::BudgetInvariantViolation);
            }
            allocation.balance
        };
        if amount > spendable {
            return Err(Error::InsufficientAllocationBalance);
        }
        if !allocation.allowed_recipients.contains(recipient) {
            return Err(Error::RecipientNotAllowed);
        }
        Ok(())
    }

    fn put_allocation(env: &Env, allocation: &Allocation) {
        let key = DataKey::Allocation(allocation.id);
        env.storage().persistent().set(&key, allocation);
        Self::bump_persistent_ttl(env, &key);
    }

    fn put_payment(env: &Env, payment: &Payment) {
        let key = DataKey::Payment(payment.id);
        env.storage().persistent().set(&key, payment);
        Self::bump_persistent_ttl(env, &key);
    }

    fn validate_token_interface(env: &Env, token: &Address) -> Result<u32, Error> {
        let client = token::Client::new(env, token);
        let decimals = client
            .try_decimals()
            .ok()
            .and_then(Result::ok)
            .ok_or(Error::IncompatibleToken)?;
        // Support explicit integer-unit precision; disallow unreasonable
        // decimals which make cross-component UI conversions unsafe.
        if decimals > 18 {
            return Err(Error::UnsupportedTokenDecimals);
        }
        client
            .try_balance(&env.current_contract_address())
            .ok()
            .and_then(Result::ok)
            .ok_or(Error::IncompatibleToken)?;
        Ok(decimals)
    }

    fn ensure_recorded_token_compatibility(env: &Env, token: &Address) -> Result<(), Error> {
        let key = DataKey::TokenDecimals(token.clone());
        let recorded: u32 = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(Error::IncompatibleToken)?;
        Self::bump_persistent_ttl(env, &key);
        if Self::validate_token_interface(env, token)? != recorded {
            return Err(Error::IncompatibleToken);
        }
        Ok(())
    }

    fn token_is_allowed(env: &Env, token: &Address) -> bool {
        let key = DataKey::AllowedToken(token.clone());
        let allowed = env
            .storage()
            .persistent()
            .get::<_, bool>(&key)
            .unwrap_or(false);
        if allowed {
            Self::bump_persistent_ttl(env, &key);
        }
        allowed
    }

    fn bump_instance_ttl(env: &Env) {
        env.storage()
            .instance()
            .extend_ttl(TTL_RENEWAL_THRESHOLD, TTL_RENEWAL_TARGET);
    }

    fn bump_persistent_ttl(env: &Env, key: &DataKey) {
        env.storage()
            .persistent()
            .extend_ttl(key, TTL_RENEWAL_THRESHOLD, TTL_RENEWAL_TARGET);
    }
}

#[cfg(test)]
mod test {
    extern crate std;
    use super::*;
    use soroban_sdk::testutils::{
        storage::{Instance as _, Persistent as _},
        Address as _, Events as _, Ledger as _,
    };
    use soroban_sdk::{token::StellarAssetClient, BytesN};

    #[contract]
    struct TestAccount;

    #[contractimpl]
    impl TestAccount {
        pub fn noop() {}
    }

    struct TestContext {
        env: Env,
        contract_id: Address,
        owner: Address,
        guardian: Address,
        approver: Address,
        refund_address: Address,
        token: Address,
        recipient: Address,
    }

    fn setup() -> TestContext {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register(StellocVault, ());
        let client = StellocVaultClient::new(&env, &contract_id);
        let owner = env.register(TestAccount, ());
        let guardian = env.register(TestAccount, ());
        client.initialize(&owner);
        client.configure_governance(
            &Vec::from_array(&env, [owner.clone(), guardian.clone()]),
            &2,
        );
        let token = env
            .register_stellar_asset_contract_v2(Address::generate(&env))
            .address();
        let initial_ledger = env.ledger().sequence();
        let approvals = Vec::from_array(&env, [owner.clone(), guardian.clone()]);
        let ready = client.schedule_token_change(&token, &true, &approvals);
        env.ledger().set_sequence_number(ready);
        client.set_token_allowed(&token, &true, &approvals);
        // The test ledger rewinds only to retain legacy boundary tests with
        // fixed expiry ledgers (10 and 100). This is impossible on network.
        env.ledger().set_sequence_number(initial_ledger);

        TestContext {
            approver: env.register(TestAccount, ()),
            refund_address: env.register(TestAccount, ()),
            token,
            recipient: env.register(TestAccount, ()),
            env,
            contract_id,
            owner,
            guardian,
        }
    }

    fn quorum(context: &TestContext) -> Vec<Address> {
        Vec::from_array(
            &context.env,
            [context.owner.clone(), context.guardian.clone()],
        )
    }

    fn create_allocation(context: &TestContext, per_payment_limit: i128) {
        create_allocation_with_expiry(context, 1, per_payment_limit, 100);
    }

    fn create_allocation_with_expiry(
        context: &TestContext,
        id: u64,
        per_payment_limit: i128,
        expires_at_ledger: u32,
    ) {
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        let recipients = Vec::from_array(&context.env, [context.recipient.clone()]);
        client.create_allocation(&AllocationPolicy {
            id,
            owner: context.owner.clone(),
            approver: context.approver.clone(),
            refund_address: context.refund_address.clone(),
            token: context.token.clone(),
            per_payment_limit,
            expires_at_ledger,
            allowed_recipients: recipients,
        });
    }

    fn deposit_into_allocation(context: &TestContext, allocation_id: u64, amount: i128) {
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        let asset = StellarAssetClient::new(&context.env, &context.token);
        asset.mint(&context.owner, &amount);
        client.deposit(&allocation_id, &context.owner, &amount);
    }

    #[test]
    fn unapproved_signers_cannot_reject_or_release_reserved_funds() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        create_allocation(&context, 100);
        deposit_into_allocation(&context, 1, 100);
        let payment_id = client.request_payment(
            &1,
            &context.recipient,
            &35,
            &BytesN::from_array(&context.env, &[97; 32]),
        );
        let old_audit = client.get_audit_checkpoint(&1);
        // set_auths disables mock_all_auths and rejects calls without signatures.
        context.env.set_auths(&[]);
        assert!(client
            .try_reject_payment(&payment_id, &context.approver)
            .is_err());
        context.env.mock_all_auths();
        assert_eq!(client.get_allocation_accounting(&1).reserved, 35);
        assert_eq!(client.get_audit_checkpoint(&1), old_audit);
        client.reject_payment(&payment_id, &context.approver);
        assert_eq!(client.get_allocation_accounting(&1).reserved, 0);
    }

    #[test]
    fn rejected_payments_release_reservations_and_cannot_be_revived() {
        let context = setup();
        let vault = StellocVaultClient::new(&context.env, &context.contract_id);
        create_allocation(&context, 100);
        deposit_into_allocation(&context, 1, 100);
        let payment_id = vault.request_payment(
            &1,
            &context.recipient,
            &40,
            &BytesN::from_array(&context.env, &[95; 32]),
        );
        assert_eq!(
            vault.try_reject_payment(&payment_id, &context.owner),
            Err(Ok(Error::RequesterCannotApprove))
        );
        assert_eq!(
            vault.try_reject_payment(&payment_id, &context.guardian),
            Err(Ok(Error::ApproverNotAllowed))
        );
        vault.reject_payment(&payment_id, &context.approver);
        let accounting = vault.get_allocation_accounting(&1);
        assert_eq!(accounting.reserved, 0);
        assert_eq!(accounting.approved, 0);
        assert_eq!(vault.get_allocation(&1).balance, 100);
        assert_eq!(
            vault.try_reject_payment(&payment_id, &context.approver),
            Err(Ok(Error::PaymentRejected))
        );
        assert_eq!(
            vault.try_approve_payment(&payment_id),
            Err(Ok(Error::PaymentRejected))
        );
        assert_eq!(
            vault.try_cancel_payment(&payment_id),
            Err(Ok(Error::PaymentRejected))
        );
        assert_eq!(
            vault.try_execute_payment(&payment_id),
            Err(Ok(Error::PaymentRejected))
        );
    }

    #[test]
    fn evidence_commitments_are_nonempty_immutable_and_audited() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        assert_eq!(client.get_audit_checkpoint(&1).sequence, 0);
        create_allocation(&context, 100);
        let after_creation = client.get_audit_checkpoint(&1);
        assert_eq!(after_creation.sequence, 2);
        deposit_into_allocation(&context, 1, 100);
        let before_request = client.get_audit_checkpoint(&1);
        assert!(before_request.sequence > after_creation.sequence);

        assert_eq!(
            client.try_request_payment(
                &1,
                &context.recipient,
                &10,
                &BytesN::from_array(&context.env, &[0; 32]),
            ),
            Err(Ok(Error::InvalidEvidenceDigest))
        );
        assert_eq!(client.get_audit_checkpoint(&1), before_request);
        assert_eq!(client.get_allocation(&1).balance, 100);

        let evidence = BytesN::from_array(&context.env, &[91; 32]);
        let payment_id = client.request_payment(&1, &context.recipient, &25, &evidence);
        assert_eq!(client.get_payment(&payment_id).reference, evidence);
        let requested = client.get_audit_checkpoint(&1);
        assert_eq!(requested.sequence, before_request.sequence + 1);
        assert_ne!(requested.digest, before_request.digest);
        client.approve_payment(&payment_id);
        let approved = client.get_audit_checkpoint(&1);
        assert_eq!(approved.sequence, requested.sequence + 1);
        client.execute_payment(&payment_id);
        let executed = client.get_audit_checkpoint(&1);
        assert_eq!(executed.sequence, approved.sequence + 1);
        assert_ne!(executed.digest, approved.digest);
        assert_eq!(client.get_payment(&payment_id).reference, evidence);
        assert_eq!(client.get_allocation(&1).balance, 75);
        assert_eq!(
            client.try_execute_payment(&payment_id),
            Err(Ok(Error::PaymentAlreadyExecuted))
        );
        assert_eq!(client.get_audit_checkpoint(&1), executed);
    }

    /// Reproducible, deterministic stateful fuzzing: seed and step identify
    /// any failure without relying on external services or nondeterminism.
    #[test]
    fn generated_action_sequences_preserve_budget_and_token_invariants() {
        let seeds: [u64; 12] = [1, 2, 3, 4, 5, 11, 23, 42, 99, 321, 2026, 65537];
        for seed in seeds {
            let context = setup();
            let client = StellocVaultClient::new(&context.env, &context.contract_id);
            let token_client = token::Client::new(&context.env, &context.token);
            create_allocation(&context, 100);
            deposit_into_allocation(&context, 1, 1_000);
            let mut ids = Vec::<u64>::new(&context.env);
            let mut random = seed;
            for step in 0..40_u32 {
                random ^= random << 13;
                random ^= random >> 7;
                random ^= random << 17;
                match random % 9 {
                    0 | 1 => {
                        let amount = (random % 126) as i128;
                        let digest =
                            BytesN::from_array(&context.env, &[((step % 251) + 1) as u8; 32]);
                        if let Ok(Ok(id)) =
                            client.try_request_payment(&1, &context.recipient, &amount, &digest)
                        {
                            ids.push_back(id);
                        }
                    }
                    2..=5 if !ids.is_empty() => {
                        let id = ids.get((random as u32) % ids.len()).unwrap();
                        match random % 9 {
                            2 => {
                                let _ = client.try_approve_payment(&id);
                            }
                            3 => {
                                let _ = client.try_execute_payment(&id);
                            }
                            4 => {
                                let _ = client.try_cancel_payment(&id);
                            }
                            _ => {
                                let _ = client.try_reject_payment(&id, &context.approver);
                            }
                        }
                    }
                    6 => {
                        let _ = client.try_pause_allocation(&1, &quorum(&context));
                    }
                    7 => {
                        let _ = client.try_resume_allocation(&1, &quorum(&context));
                    }
                    _ => {
                        if step > 25 {
                            context.env.ledger().set_sequence_number(101);
                            let _ = client.try_reclaim_expired(&1);
                        }
                    }
                }
                let allocation = client.get_allocation(&1);
                let accounting = client.get_allocation_accounting(&1);
                assert_eq!(
                    accounting.funded,
                    accounting.spent + accounting.refunded + allocation.balance,
                    "seed={seed} step={step}: conservation failed"
                );
                assert!(
                    accounting.approved >= 0
                        && accounting.approved <= accounting.reserved
                        && accounting.reserved <= allocation.balance,
                    "seed={seed} step={step}: reservation invariant failed"
                );
                assert_eq!(
                    token_client.balance(&context.contract_id),
                    allocation.balance,
                    "seed={seed} step={step}: vault balance mismatch"
                );
                assert_eq!(
                    token_client.balance(&context.recipient),
                    accounting.spent,
                    "seed={seed} step={step}: recipient double spend"
                );
                assert_eq!(
                    token_client.balance(&context.refund_address),
                    accounting.refunded,
                    "seed={seed} step={step}: refund mismatch"
                );
            }
        }
    }

    #[test]
    fn creates_and_persists_an_allocation() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        let recipients = Vec::from_array(&context.env, [context.recipient.clone()]);
        create_allocation(&context, 5_000);

        assert_eq!(
            client.get_allocation(&1),
            Allocation {
                id: 1,
                owner: context.owner,
                approver: context.approver,
                refund_address: context.refund_address,
                token: context.token,
                balance: 0,
                per_payment_limit: 5_000,
                expires_at_ledger: 100,
                allowed_recipients: recipients,
            }
        );
    }

    #[test]
    fn rejects_duplicate_allocation_ids() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        let recipients = Vec::from_array(&context.env, [context.recipient.clone()]);
        create_allocation(&context, 1);

        assert_eq!(
            client.try_create_allocation(&AllocationPolicy {
                id: 1,
                owner: context.owner.clone(),
                approver: context.approver.clone(),
                refund_address: context.refund_address.clone(),
                token: context.token.clone(),
                per_payment_limit: 1,
                expires_at_ledger: 100,
                allowed_recipients: recipients,
            }),
            Err(Ok(Error::AllocationAlreadyExists))
        );
    }

    #[test]
    fn rejects_a_second_initialization() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);

        assert_eq!(
            client.try_initialize(&context.owner),
            Err(Ok(Error::AlreadyInitialized))
        );
    }

    #[test]
    fn only_allowlisted_tokens_can_back_new_allocations() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        let unapproved_token = context
            .env
            .register_stellar_asset_contract_v2(Address::generate(&context.env))
            .address();
        let recipients = Vec::from_array(&context.env, [context.recipient.clone()]);

        assert!(!client.is_token_allowed(&unapproved_token));
        assert_eq!(
            client.try_create_allocation(&AllocationPolicy {
                id: 2,
                owner: context.owner.clone(),
                approver: context.approver.clone(),
                refund_address: context.refund_address.clone(),
                token: unapproved_token.clone(),
                per_payment_limit: 100,
                expires_at_ledger: 100,
                allowed_recipients: recipients.clone(),
            }),
            Err(Ok(Error::TokenNotAllowed))
        );

        let old_ledger = context.env.ledger().sequence();
        let ready = client.schedule_token_change(&unapproved_token, &true, &quorum(&context));
        context.env.ledger().set_sequence_number(ready);
        client.set_token_allowed(&unapproved_token, &true, &quorum(&context));
        context.env.ledger().set_sequence_number(old_ledger);
        assert_eq!(context.env.auths()[0].0, context.owner);
        assert!(client.is_token_allowed(&unapproved_token));
        client.create_allocation(&AllocationPolicy {
            id: 2,
            owner: context.owner.clone(),
            approver: context.approver.clone(),
            refund_address: context.refund_address.clone(),
            token: unapproved_token,
            per_payment_limit: 100,
            expires_at_ledger: 100,
            allowed_recipients: recipients,
        });
    }

    #[test]
    fn allocation_policy_rejects_empty_recipients_and_nonfuture_expiry() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);

        assert_eq!(
            client.try_create_allocation(&AllocationPolicy {
                id: 1,
                owner: context.owner.clone(),
                approver: context.approver.clone(),
                refund_address: context.refund_address.clone(),
                token: context.token.clone(),
                per_payment_limit: 100,
                expires_at_ledger: 100,
                allowed_recipients: Vec::new(&context.env),
            }),
            Err(Ok(Error::NoAllowedRecipients))
        );

        let recipients = Vec::from_array(&context.env, [context.recipient.clone()]);
        assert_eq!(
            client.try_create_allocation(&AllocationPolicy {
                id: 1,
                owner: context.owner.clone(),
                approver: context.approver.clone(),
                refund_address: context.refund_address.clone(),
                token: context.token.clone(),
                per_payment_limit: 100,
                expires_at_ledger: context.env.ledger().sequence(),
                allowed_recipients: recipients,
            }),
            Err(Ok(Error::ExpiryNotInFuture))
        );

        let mut excessive_recipients = Vec::new(&context.env);
        for _ in 0..=MAX_ALLOWED_RECIPIENTS {
            excessive_recipients.push_back(Address::generate(&context.env));
        }
        assert_eq!(
            client.try_create_allocation(&AllocationPolicy {
                id: 1,
                owner: context.owner.clone(),
                approver: context.approver.clone(),
                refund_address: context.refund_address.clone(),
                token: context.token.clone(),
                per_payment_limit: 100,
                expires_at_ledger: 100,
                allowed_recipients: excessive_recipients,
            }),
            Err(Ok(Error::TooManyAllowedRecipients))
        );
    }

    #[test]
    fn requires_an_independent_approver() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        let recipients = Vec::from_array(&context.env, [context.recipient.clone()]);

        assert_eq!(
            client.try_create_allocation(&AllocationPolicy {
                id: 1,
                owner: context.owner.clone(),
                approver: context.owner.clone(),
                refund_address: context.refund_address.clone(),
                token: context.token.clone(),
                per_payment_limit: 100,
                expires_at_ledger: 100,
                allowed_recipients: recipients,
            }),
            Err(Ok(Error::ApproverMustDifferFromOwner))
        );
    }

    #[test]
    fn rejects_payment_requests_above_the_allocation_limit() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        create_allocation(&context, 50);
        deposit_into_allocation(&context, 1, 100);

        assert_eq!(
            client.try_request_payment(
                &1,
                &context.recipient,
                &51,
                &BytesN::from_array(&context.env, &[0; 32]),
            ),
            Err(Ok(Error::PaymentLimitExceeded))
        );
    }

    #[test]
    fn rejects_payment_requests_to_recipients_outside_the_policy() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        let unapproved_recipient = Address::generate(&context.env);
        create_allocation(&context, 100);
        deposit_into_allocation(&context, 1, 100);

        assert_eq!(
            client.try_request_payment(
                &1,
                &unapproved_recipient,
                &50,
                &BytesN::from_array(&context.env, &[1; 32]),
            ),
            Err(Ok(Error::RecipientNotAllowed))
        );
    }

    #[test]
    fn rejects_payment_requests_after_an_allocation_expires() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        create_allocation(&context, 100);
        deposit_into_allocation(&context, 1, 100);
        context.env.ledger().set_sequence_number(101);

        assert_eq!(
            client.try_request_payment(
                &1,
                &context.recipient,
                &50,
                &BytesN::from_array(&context.env, &[2; 32]),
            ),
            Err(Ok(Error::AllocationExpired))
        );
    }

    #[test]
    fn rejects_deposits_and_approvals_after_expiry() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        let asset = StellarAssetClient::new(&context.env, &context.token);
        let token_client = token::Client::new(&context.env, &context.token);
        create_allocation_with_expiry(&context, 1, 100, 10);
        deposit_into_allocation(&context, 1, 100);
        let payment_id = client.request_payment(
            &1,
            &context.recipient,
            &40,
            &BytesN::from_array(&context.env, &[9; 32]),
        );
        asset.mint(&context.owner, &25);
        context.env.ledger().set_sequence_number(11);

        assert_eq!(
            client.try_deposit(&1, &context.owner, &25),
            Err(Ok(Error::AllocationExpired))
        );
        assert_eq!(
            client.try_approve_payment(&payment_id),
            Err(Ok(Error::AllocationExpired))
        );
        assert_eq!(client.get_allocation(&1).balance, 100);
        assert!(!client.get_payment(&payment_id).approved);
        assert_eq!(token_client.balance(&context.contract_id), 100);
        assert_eq!(token_client.balance(&context.owner), 25);
    }

    #[test]
    fn expired_balance_is_reclaimed_only_to_the_precommitted_address() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        let token_client = token::Client::new(&context.env, &context.token);
        create_allocation_with_expiry(&context, 1, 100, 10);
        deposit_into_allocation(&context, 1, 100);

        assert_eq!(
            client.try_reclaim_expired(&1),
            Err(Ok(Error::AllocationNotExpired))
        );
        context.env.ledger().set_sequence_number(11);
        assert_eq!(client.reclaim_expired(&1), 100);
        assert!(context.env.auths().is_empty());
        assert_eq!(client.get_allocation(&1).balance, 0);
        assert_eq!(token_client.balance(&context.contract_id), 0);
        assert_eq!(token_client.balance(&context.refund_address), 100);
        assert_eq!(token_client.balance(&context.owner), 0);
        assert_eq!(
            client.try_reclaim_expired(&1),
            Err(Ok(Error::NoFundsToReclaim))
        );
    }

    #[test]
    fn rejects_payment_requests_that_exceed_the_funded_balance() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        create_allocation(&context, 100);
        deposit_into_allocation(&context, 1, 25);

        assert_eq!(
            client.try_request_payment(
                &1,
                &context.recipient,
                &26,
                &BytesN::from_array(&context.env, &[3; 32]),
            ),
            Err(Ok(Error::InsufficientAllocationBalance))
        );
    }

    #[test]
    fn an_unapproved_payment_cannot_settle() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        let token_client = token::Client::new(&context.env, &context.token);
        create_allocation(&context, 100);
        deposit_into_allocation(&context, 1, 100);
        let payment_id = client.request_payment(
            &1,
            &context.recipient,
            &40,
            &BytesN::from_array(&context.env, &[4; 32]),
        );

        assert_eq!(
            client.try_execute_payment(&payment_id),
            Err(Ok(Error::PaymentNotApproved))
        );
        assert_eq!(client.get_allocation(&1).balance, 100);
        assert!(!client.get_payment(&payment_id).approved);
        assert!(!client.get_payment(&payment_id).executed);
        assert_eq!(token_client.balance(&context.contract_id), 100);
        assert_eq!(token_client.balance(&context.recipient), 0);
    }

    #[test]
    fn approved_payment_moves_the_exact_amount_from_its_allocation_only() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        let token_client = token::Client::new(&context.env, &context.token);
        create_allocation(&context, 100);
        create_allocation_with_expiry(&context, 2, 100, 100);
        deposit_into_allocation(&context, 1, 100);
        deposit_into_allocation(&context, 2, 70);
        let payment_id = client.request_payment(
            &1,
            &context.recipient,
            &40,
            &BytesN::from_array(&context.env, &[5; 32]),
        );

        client.approve_payment(&payment_id);
        client.execute_payment(&payment_id);

        assert_eq!(client.get_allocation(&1).balance, 60);
        assert_eq!(client.get_allocation(&2).balance, 70);
        assert_eq!(token_client.balance(&context.contract_id), 130);
        assert_eq!(token_client.balance(&context.recipient), 40);
        assert_eq!(
            client.get_payment(&payment_id),
            Payment {
                id: payment_id,
                allocation_id: 1,
                recipient: context.recipient.clone(),
                amount: 40,
                reference: BytesN::from_array(&context.env, &[5; 32]),
                approved: true,
                executed: true,
            }
        );
        assert_eq!(
            client.try_execute_payment(&payment_id),
            Err(Ok(Error::PaymentAlreadyExecuted))
        );
    }

    #[test]
    fn an_approved_payment_cannot_settle_after_expiry() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        let token_client = token::Client::new(&context.env, &context.token);
        create_allocation_with_expiry(&context, 1, 100, 10);
        deposit_into_allocation(&context, 1, 100);
        let payment_id = client.request_payment(
            &1,
            &context.recipient,
            &40,
            &BytesN::from_array(&context.env, &[6; 32]),
        );
        client.approve_payment(&payment_id);
        context.env.ledger().set_sequence_number(11);

        assert_eq!(
            client.try_execute_payment(&payment_id),
            Err(Ok(Error::AllocationExpired))
        );
        assert_eq!(client.get_allocation(&1).balance, 100);
        assert!(client.get_payment(&payment_id).approved);
        assert!(!client.get_payment(&payment_id).executed);
        assert_eq!(token_client.balance(&context.contract_id), 100);
        assert_eq!(token_client.balance(&context.recipient), 0);
    }

    #[test]
    fn rejected_requests_never_change_allocation_or_create_payment_state() {
        struct RejectedCase {
            limit: i128,
            funded: i128,
            amount: i128,
            recipient_allowed: bool,
            expired: bool,
            expected: Error,
        }

        let cases = [
            RejectedCase {
                limit: 100,
                funded: 100,
                amount: 0,
                recipient_allowed: true,
                expired: false,
                expected: Error::InvalidAmount,
            },
            RejectedCase {
                limit: 100,
                funded: 100,
                amount: -1,
                recipient_allowed: true,
                expired: false,
                expected: Error::InvalidAmount,
            },
            RejectedCase {
                limit: 50,
                funded: 100,
                amount: 51,
                recipient_allowed: true,
                expired: false,
                expected: Error::PaymentLimitExceeded,
            },
            RejectedCase {
                limit: 100,
                funded: 25,
                amount: 26,
                recipient_allowed: true,
                expired: false,
                expected: Error::InsufficientAllocationBalance,
            },
            RejectedCase {
                limit: 100,
                funded: 100,
                amount: 50,
                recipient_allowed: false,
                expired: false,
                expected: Error::RecipientNotAllowed,
            },
            RejectedCase {
                limit: 100,
                funded: 100,
                amount: 50,
                recipient_allowed: true,
                expired: true,
                expected: Error::AllocationExpired,
            },
        ];

        for (index, case) in cases.iter().enumerate() {
            let context = setup();
            let client = StellocVaultClient::new(&context.env, &context.contract_id);
            let token_client = token::Client::new(&context.env, &context.token);
            create_allocation_with_expiry(&context, 1, case.limit, 10);
            deposit_into_allocation(&context, 1, case.funded);
            let original = client.get_allocation(&1);
            let recipient = if case.recipient_allowed {
                context.recipient.clone()
            } else {
                Address::generate(&context.env)
            };
            if case.expired {
                context.env.ledger().set_sequence_number(11);
            }

            assert_eq!(
                client.try_request_payment(
                    &1,
                    &recipient,
                    &case.amount,
                    &BytesN::from_array(&context.env, &[index as u8; 32]),
                ),
                Err(Ok(case.expected)),
                "rejection case {index} returned the wrong policy error"
            );
            assert_eq!(
                client.get_allocation(&1),
                original,
                "rejection case {index} changed allocation state"
            );
            assert_eq!(
                token_client.balance(&context.contract_id),
                case.funded,
                "rejection case {index} changed vault tokens"
            );
            assert_eq!(
                token_client.balance(&recipient),
                0,
                "rejection case {index} paid a recipient"
            );
            assert_eq!(
                client.try_get_payment(&1),
                Err(Ok(Error::PaymentNotFound)),
                "rejection case {index} created payment state"
            );
        }
    }

    #[test]
    fn deterministic_amount_matrix_enforces_balance_and_limit_boundaries() {
        let limits = [1_i128, 2, 50, 99, 100, 200];
        let amounts = [1_i128, 2, 50, 99, 100, 101];

        for limit in limits {
            for amount in amounts {
                let context = setup();
                let client = StellocVaultClient::new(&context.env, &context.contract_id);
                create_allocation(&context, limit);
                deposit_into_allocation(&context, 1, 100);
                let result = client.try_request_payment(
                    &1,
                    &context.recipient,
                    &amount,
                    &BytesN::from_array(&context.env, &[7; 32]),
                );

                if amount <= limit && amount <= 100 {
                    assert!(
                        result.is_ok(),
                        "amount {amount} within limit {limit} was rejected"
                    );
                } else if amount > limit {
                    assert_eq!(result, Err(Ok(Error::PaymentLimitExceeded)));
                } else {
                    assert_eq!(result, Err(Ok(Error::InsufficientAllocationBalance)));
                }
            }
        }
    }

    #[test]
    fn authorization_is_required_from_the_role_that_advances_each_state() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        create_allocation(&context, 100);
        assert_eq!(context.env.auths()[0].0, context.owner);

        deposit_into_allocation(&context, 1, 100);
        let payment_id = client.request_payment(
            &1,
            &context.recipient,
            &40,
            &BytesN::from_array(&context.env, &[8; 32]),
        );
        assert_eq!(context.env.auths()[0].0, context.owner);

        client.approve_payment(&payment_id);
        assert_eq!(context.env.auths()[0].0, context.approver);
    }

    #[test]
    fn allocation_balance_cannot_overflow_on_deposit() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        let asset = StellarAssetClient::new(&context.env, &context.token);
        let token_client = token::Client::new(&context.env, &context.token);
        let second_funder = Address::generate(&context.env);
        create_allocation(&context, i128::MAX);
        asset.mint(&context.owner, &i128::MAX);
        client.deposit(&1, &context.owner, &i128::MAX);
        asset.mint(&second_funder, &1);

        assert_eq!(
            client.try_deposit(&1, &second_funder, &1),
            Err(Ok(Error::InvalidAmount))
        );
        assert_eq!(client.get_allocation(&1).balance, i128::MAX);
        assert_eq!(token_client.balance(&context.contract_id), i128::MAX);
        assert_eq!(token_client.balance(&second_funder), 1);
    }

    #[test]
    fn payment_identifier_cannot_wrap_or_create_partial_state() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        create_allocation(&context, 100);
        deposit_into_allocation(&context, 1, 100);
        context.env.as_contract(&context.contract_id, || {
            context
                .env
                .storage()
                .instance()
                .set(&DataKey::NextPaymentId, &u64::MAX);
        });

        assert_eq!(
            client.try_request_payment(
                &1,
                &context.recipient,
                &10,
                &BytesN::from_array(&context.env, &[10; 32]),
            ),
            Err(Ok(Error::PaymentIdOverflow))
        );
        assert_eq!(
            client.try_get_payment(&u64::MAX),
            Err(Ok(Error::PaymentNotFound))
        );
        assert_eq!(client.get_allocation(&1).balance, 100);
    }

    #[test]
    fn active_contract_and_allocation_state_receive_long_ttl() {
        let context = setup();
        create_allocation(&context, 100);

        context.env.as_contract(&context.contract_id, || {
            let instance_ttl = context.env.storage().instance().get_ttl();
            let allocation_ttl = context
                .env
                .storage()
                .persistent()
                .get_ttl(&DataKey::Allocation(1));
            assert!(instance_ttl >= TTL_RENEWAL_TARGET);
            assert!(allocation_ttl >= TTL_RENEWAL_TARGET);
        });
    }

    #[test]
    fn reservation_accounting_prevents_overcommit_and_reconciles_transfers() {
        let c = setup();
        let vault = StellocVaultClient::new(&c.env, &c.contract_id);
        let token_client = token::Client::new(&c.env, &c.token);
        create_allocation(&c, 100);
        deposit_into_allocation(&c, 1, 100);
        let p1 = vault.request_payment(
            &1,
            &c.recipient,
            &70,
            &BytesN::from_array(&c.env, &[21; 32]),
        );
        assert_eq!(
            vault.get_allocation_accounting(&1),
            AllocationAccounting {
                funded: 100,
                reserved: 70,
                approved: 0,
                spent: 0,
                refunded: 0
            }
        );
        assert_eq!(
            vault.try_request_payment(
                &1,
                &c.recipient,
                &40,
                &BytesN::from_array(&c.env, &[22; 32])
            ),
            Err(Ok(Error::InsufficientAllocationBalance))
        );
        let p2 = vault.request_payment(
            &1,
            &c.recipient,
            &30,
            &BytesN::from_array(&c.env, &[23; 32]),
        );
        assert_eq!(vault.get_allocation_accounting(&1).reserved, 100);
        vault.approve_payment(&p1);
        assert_eq!(vault.get_allocation_accounting(&1).approved, 70);
        vault.execute_payment(&p1);
        assert_eq!(
            vault.get_allocation_accounting(&1),
            AllocationAccounting {
                funded: 100,
                reserved: 30,
                approved: 0,
                spent: 70,
                refunded: 0
            }
        );
        assert_eq!(vault.get_allocation(&1).balance, 30);
        vault.approve_payment(&p2);
        vault.execute_payment(&p2);
        assert_eq!(
            vault.get_allocation_accounting(&1),
            AllocationAccounting {
                funded: 100,
                reserved: 0,
                approved: 0,
                spent: 100,
                refunded: 0
            }
        );
        assert_eq!(token_client.balance(&c.contract_id), 0);
        assert_eq!(token_client.balance(&c.recipient), 100);
    }

    #[test]
    fn cancelled_requests_release_reservations_and_cannot_settle() {
        let c = setup();
        let vault = StellocVaultClient::new(&c.env, &c.contract_id);
        create_allocation(&c, 100);
        deposit_into_allocation(&c, 1, 100);
        let p1 = vault.request_payment(
            &1,
            &c.recipient,
            &80,
            &BytesN::from_array(&c.env, &[24; 32]),
        );
        vault.approve_payment(&p1);
        vault.cancel_payment(&p1);
        assert_eq!(vault.get_allocation_accounting(&1).reserved, 0);
        assert_eq!(
            vault.try_execute_payment(&p1),
            Err(Ok(Error::PaymentCancelled))
        );
        assert_eq!(
            vault.try_cancel_payment(&p1),
            Err(Ok(Error::PaymentAlreadyCancelled))
        );
        let p2 = vault.request_payment(
            &1,
            &c.recipient,
            &90,
            &BytesN::from_array(&c.env, &[25; 32]),
        );
        vault.approve_payment(&p2);
        vault.execute_payment(&p2);
        assert_eq!(
            vault.get_allocation_accounting(&1),
            AllocationAccounting {
                funded: 100,
                reserved: 0,
                approved: 0,
                spent: 90,
                refunded: 0
            }
        );
    }

    #[test]
    fn refund_reconciles_spent_reserved_and_unspent_funds_after_expiry() {
        let c = setup();
        let vault = StellocVaultClient::new(&c.env, &c.contract_id);
        let token_client = token::Client::new(&c.env, &c.token);
        create_allocation_with_expiry(&c, 1, 100, 20);
        deposit_into_allocation(&c, 1, 100);
        let p1 = vault.request_payment(
            &1,
            &c.recipient,
            &30,
            &BytesN::from_array(&c.env, &[26; 32]),
        );
        let p2 = vault.request_payment(
            &1,
            &c.recipient,
            &20,
            &BytesN::from_array(&c.env, &[27; 32]),
        );
        vault.approve_payment(&p1);
        vault.execute_payment(&p1);
        assert_eq!(vault.get_allocation_accounting(&1).reserved, 20);
        c.env.ledger().set_sequence_number(21);
        assert_eq!(vault.reclaim_expired(&1), 70);
        assert_eq!(
            vault.get_allocation_accounting(&1),
            AllocationAccounting {
                funded: 100,
                reserved: 0,
                approved: 0,
                spent: 30,
                refunded: 70
            }
        );
        assert_eq!(token_client.balance(&c.refund_address), 70);
        assert_eq!(token_client.balance(&c.recipient), 30);
        assert_eq!(token_client.balance(&c.contract_id), 0);
        assert_eq!(
            vault.try_execute_payment(&p2),
            Err(Ok(Error::PaymentNotApproved))
        );
    }

    #[test]
    fn recipient_rules_reject_duplicates_self_payments_and_vault_destination() {
        let c = setup();
        let vault = StellocVaultClient::new(&c.env, &c.contract_id);
        let recipients = Vec::from_array(&c.env, [c.recipient.clone(), c.recipient.clone()]);
        assert_eq!(
            vault.try_create_allocation(&AllocationPolicy {
                id: 1,
                owner: c.owner.clone(),
                approver: c.approver.clone(),
                refund_address: c.refund_address.clone(),
                token: c.token.clone(),
                per_payment_limit: 100,
                expires_at_ledger: 100,
                allowed_recipients: recipients,
            }),
            Err(Ok(Error::DuplicateRecipient))
        );
        assert_eq!(
            vault.try_create_allocation(&AllocationPolicy {
                id: 1,
                owner: c.owner.clone(),
                approver: c.contract_id.clone(),
                refund_address: c.refund_address.clone(),
                token: c.token.clone(),
                per_payment_limit: 100,
                expires_at_ledger: 100,
                allowed_recipients: Vec::from_array(&c.env, [c.recipient.clone()]),
            }),
            Err(Ok(Error::InvalidApprovalPolicy))
        );
        for rejected in [c.owner.clone(), c.approver.clone(), c.contract_id.clone()] {
            assert_eq!(
                vault.try_create_allocation(&AllocationPolicy {
                    id: 1,
                    owner: c.owner.clone(),
                    approver: c.approver.clone(),
                    refund_address: c.refund_address.clone(),
                    token: c.token.clone(),
                    per_payment_limit: 100,
                    expires_at_ledger: 100,
                    allowed_recipients: Vec::from_array(&c.env, [rejected]),
                }),
                Err(Ok(Error::InvalidRecipient))
            );
        }
    }

    #[test]
    fn recipient_update_requires_two_roles_delay_and_no_reservations() {
        let c = setup();
        let vault = StellocVaultClient::new(&c.env, &c.contract_id);
        let newcomer = Address::generate(&c.env);
        create_allocation(&c, 100);
        deposit_into_allocation(&c, 1, 100);
        let old_payment = vault.request_payment(
            &1,
            &c.recipient,
            &10,
            &BytesN::from_array(&c.env, &[28; 32]),
        );
        assert_eq!(
            vault.try_schedule_recipient_change(&1, &Vec::from_array(&c.env, [newcomer.clone()])),
            Err(Ok(Error::ReservationsOutstanding))
        );
        vault.cancel_payment(&old_payment);
        let ready =
            vault.schedule_recipient_change(&1, &Vec::from_array(&c.env, [newcomer.clone()]));
        assert_eq!(
            vault.try_apply_recipient_change(&1),
            Err(Ok(Error::ChangeTimelocked))
        );
        c.env.ledger().set_sequence_number(ready - 1);
        assert_eq!(
            vault.try_apply_recipient_change(&1),
            Err(Ok(Error::ChangeTimelocked))
        );
        c.env.ledger().set_sequence_number(ready);
        vault.apply_recipient_change(&1);
        assert_eq!(
            vault.get_allocation(&1).allowed_recipients,
            Vec::from_array(&c.env, [newcomer.clone()])
        );
        assert_eq!(
            vault.try_request_payment(&1, &c.recipient, &5, &BytesN::from_array(&c.env, &[29; 32])),
            Err(Ok(Error::RecipientNotAllowed))
        );
        let replacement =
            vault.request_payment(&1, &newcomer, &5, &BytesN::from_array(&c.env, &[30; 32]));
        vault.approve_payment(&replacement);
        vault.execute_payment(&replacement);
    }

    #[test]
    fn quorum_count_is_distinct_and_changes_only_for_future_requests() {
        let c = setup();
        let vault = StellocVaultClient::new(&c.env, &c.contract_id);
        create_allocation(&c, 100);
        deposit_into_allocation(&c, 1, 100);
        let legacy = vault.request_payment(
            &1,
            &c.recipient,
            &10,
            &BytesN::from_array(&c.env, &[31; 32]),
        );
        let another = Address::generate(&c.env);
        let next = ApprovalPolicy {
            approvers: Vec::from_array(&c.env, [c.approver.clone(), another.clone()]),
            threshold: 2,
            high_value_from: i128::MAX,
            high_value_delay: 0,
            version: 999,
        };
        let ready = vault.schedule_approval_policy(&1, &next);
        assert_eq!(
            vault.try_apply_approval_policy(&1),
            Err(Ok(Error::ChangeTimelocked))
        );
        c.env.ledger().set_sequence_number(ready);
        vault.apply_approval_policy(&1);
        assert_eq!(vault.get_approval_policy_for(&1).version, 2);
        assert_eq!(vault.get_payment_approvals(&legacy).threshold, 1);
        let pending = vault.request_payment(
            &1,
            &c.recipient,
            &20,
            &BytesN::from_array(&c.env, &[32; 32]),
        );
        assert_eq!(vault.get_payment_approvals(&pending).threshold, 2);
        assert_eq!(
            vault.try_approve_payment_by(&pending, &c.owner),
            Err(Ok(Error::RequesterCannotApprove))
        );
        assert_eq!(
            vault.try_approve_payment_by(&pending, &Address::generate(&c.env)),
            Err(Ok(Error::ApproverNotAllowed))
        );
        vault.approve_payment_by(&pending, &c.approver);
        assert_eq!(vault.get_payment_approvals(&pending).approved_by.len(), 1);
        assert!(!vault.get_payment(&pending).approved);
        assert_eq!(
            vault.try_approve_payment_by(&pending, &c.approver),
            Err(Ok(Error::DuplicateApproval))
        );
        assert_eq!(
            vault.try_execute_payment(&pending),
            Err(Ok(Error::PaymentNotApproved))
        );
        vault.approve_payment_by(&pending, &another);
        assert!(vault.get_payment(&pending).approved);
        assert_eq!(vault.get_allocation_accounting(&1).approved, 20);
        vault.approve_payment(&legacy);
        vault.execute_payment(&legacy);
        vault.execute_payment(&pending);
        assert_eq!(vault.get_allocation_accounting(&1).spent, 30);
    }

    #[test]
    fn high_value_release_is_timelocked_at_exact_ledger_boundary() {
        let c = setup();
        let vault = StellocVaultClient::new(&c.env, &c.contract_id);
        create_allocation(&c, 100);
        deposit_into_allocation(&c, 1, 100);
        let next = ApprovalPolicy {
            approvers: Vec::from_array(&c.env, [c.approver.clone()]),
            threshold: 1,
            high_value_from: 50,
            high_value_delay: 5,
            version: 0,
        };
        let ready = vault.schedule_approval_policy(&1, &next);
        c.env.ledger().set_sequence_number(ready);
        vault.apply_approval_policy(&1);
        let p = vault.request_payment(
            &1,
            &c.recipient,
            &50,
            &BytesN::from_array(&c.env, &[33; 32]),
        );
        vault.approve_payment(&p);
        let payment_ready = vault.get_payment_approvals(&p).ready_at_ledger;
        assert_eq!(payment_ready, ready + 5);
        assert_eq!(
            vault.try_execute_payment(&p),
            Err(Ok(Error::PaymentTimelocked))
        );
        c.env.ledger().set_sequence_number(payment_ready - 1);
        assert_eq!(
            vault.try_execute_payment(&p),
            Err(Ok(Error::PaymentTimelocked))
        );
        c.env.ledger().set_sequence_number(payment_ready);
        vault.execute_payment(&p);
        assert_eq!(vault.get_allocation(&1).balance, 50);
    }

    #[test]
    fn token_timelock_cancellation_and_two_party_emergency_pause() {
        let c = setup();
        let vault = StellocVaultClient::new(&c.env, &c.contract_id);
        let new_token = c
            .env
            .register_stellar_asset_contract_v2(Address::generate(&c.env))
            .address();
        let _ready = vault.schedule_token_change(&new_token, &true, &quorum(&c));
        assert_eq!(c.env.auths().len(), 2);
        assert_eq!(
            vault.try_set_token_allowed(&new_token, &true, &quorum(&c)),
            Err(Ok(Error::ChangeTimelocked))
        );
        vault.cancel_token_change(&new_token, &quorum(&c));
        assert_eq!(
            vault.try_set_token_allowed(&new_token, &true, &quorum(&c)),
            Err(Ok(Error::ChangeNotScheduled))
        );
        let second_ready = vault.schedule_token_change(&new_token, &true, &quorum(&c));
        c.env.ledger().set_sequence_number(second_ready);
        vault.set_token_allowed(&new_token, &true, &quorum(&c));
        assert!(vault.is_token_allowed(&new_token));
        vault.emergency_pause(&quorum(&c));
        assert_eq!(c.env.auths().len(), 2);
        assert!(vault.vault_paused());
        assert_eq!(
            vault.try_schedule_token_change(&new_token, &false, &quorum(&c)),
            Err(Ok(Error::VaultPaused))
        );
        assert_eq!(
            vault.try_emergency_pause(&quorum(&c)),
            Err(Ok(Error::VaultAlreadyPaused))
        );
        vault.emergency_unpause(&quorum(&c));
        assert!(!vault.vault_paused());
        assert_eq!(
            vault.try_emergency_unpause(&quorum(&c)),
            Err(Ok(Error::VaultNotPaused))
        );
        // The test setup's guardian remains the independent second actor.
        assert_ne!(c.guardian, c.owner);
    }

    #[test]
    fn paused_vault_blocks_new_activity_but_expired_refunds_remain_callable() {
        let c = setup();
        let vault = StellocVaultClient::new(&c.env, &c.contract_id);
        let token_client = token::Client::new(&c.env, &c.token);
        create_allocation_with_expiry(&c, 1, 100, 10);
        deposit_into_allocation(&c, 1, 80);
        let pending = vault.request_payment(
            &1,
            &c.recipient,
            &20,
            &BytesN::from_array(&c.env, &[34; 32]),
        );
        vault.approve_payment(&pending);
        vault.emergency_pause(&quorum(&c));
        assert_eq!(
            vault.try_deposit(&1, &c.owner, &10),
            Err(Ok(Error::VaultPaused))
        );
        assert_eq!(
            vault.try_request_payment(&1, &c.recipient, &1, &BytesN::from_array(&c.env, &[35; 32])),
            Err(Ok(Error::VaultPaused))
        );
        assert_eq!(
            vault.try_execute_payment(&pending),
            Err(Ok(Error::VaultPaused))
        );
        assert_eq!(
            vault.try_create_allocation(&AllocationPolicy {
                id: 2,
                owner: c.owner.clone(),
                approver: c.approver.clone(),
                refund_address: c.refund_address.clone(),
                token: c.token.clone(),
                per_payment_limit: 10,
                expires_at_ledger: 100,
                allowed_recipients: Vec::from_array(&c.env, [c.recipient.clone()]),
            }),
            Err(Ok(Error::VaultPaused))
        );
        assert_eq!(vault.get_allocation(&1).balance, 80);
        c.env.ledger().set_sequence_number(11);
        assert_eq!(vault.reclaim_expired(&1), 80);
        assert_eq!(
            vault.get_allocation_accounting(&1),
            AllocationAccounting {
                funded: 80,
                reserved: 0,
                approved: 0,
                spent: 0,
                refunded: 80
            }
        );
        assert_eq!(token_client.balance(&c.refund_address), 80);
    }

    #[test]
    fn policy_cancellation_and_invalid_thresholds_are_fail_closed() {
        let c = setup();
        let vault = StellocVaultClient::new(&c.env, &c.contract_id);
        create_allocation(&c, 100);
        let newcomer = Address::generate(&c.env);
        let new_recipients = Vec::from_array(&c.env, [newcomer]);
        vault.schedule_recipient_change(&1, &new_recipients);
        vault.cancel_recipient_change(&1);
        assert_eq!(
            vault.try_apply_recipient_change(&1),
            Err(Ok(Error::ChangeNotScheduled))
        );
        assert_eq!(
            vault.get_allocation(&1).allowed_recipients,
            Vec::from_array(&c.env, [c.recipient.clone()])
        );

        let duplicate = ApprovalPolicy {
            approvers: Vec::from_array(&c.env, [c.approver.clone(), c.approver.clone()]),
            threshold: 2,
            high_value_from: i128::MAX,
            high_value_delay: 0,
            version: 1,
        };
        assert_eq!(
            vault.try_schedule_approval_policy(&1, &duplicate),
            Err(Ok(Error::DuplicateApproval))
        );
        let owner_approver = ApprovalPolicy {
            approvers: Vec::from_array(&c.env, [c.owner.clone()]),
            threshold: 1,
            high_value_from: i128::MAX,
            high_value_delay: 0,
            version: 1,
        };
        assert_eq!(
            vault.try_schedule_approval_policy(&1, &owner_approver),
            Err(Ok(Error::RequesterCannotApprove))
        );
        let vault_as_approver = ApprovalPolicy {
            approvers: Vec::from_array(&c.env, [c.contract_id.clone()]),
            threshold: 1,
            high_value_from: i128::MAX,
            high_value_delay: 0,
            version: 1,
        };
        assert_eq!(
            vault.try_schedule_approval_policy(&1, &vault_as_approver),
            Err(Ok(Error::InvalidApprovalPolicy))
        );
        let bad_delay = ApprovalPolicy {
            approvers: Vec::from_array(&c.env, [c.approver.clone()]),
            threshold: 1,
            high_value_from: 10,
            high_value_delay: MIN_HIGH_VALUE_DELAY - 1,
            version: 1,
        };
        assert_eq!(
            vault.try_schedule_approval_policy(&1, &bad_delay),
            Err(Ok(Error::InvalidApprovalPolicy))
        );
        let valid = ApprovalPolicy {
            approvers: Vec::from_array(&c.env, [c.approver.clone()]),
            threshold: 1,
            high_value_from: 10,
            high_value_delay: MIN_HIGH_VALUE_DELAY,
            version: 1,
        };
        vault.schedule_approval_policy(&1, &valid);
        vault.cancel_approval_policy(&1);
        assert_eq!(
            vault.try_apply_approval_policy(&1),
            Err(Ok(Error::ChangeNotScheduled))
        );
        assert_eq!(vault.get_approval_policy_for(&1).version, 1);
    }

    #[test]
    fn governance_bootstrap_requires_distinct_signers_and_quorum() {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register(StellocVault, ());
        let vault = StellocVaultClient::new(&env, &contract_id);
        let admin = Address::generate(&env);
        let second = Address::generate(&env);
        vault.initialize(&admin);
        assert_eq!(
            vault.try_configure_governance(
                &Vec::from_array(&env, [admin.clone(), admin.clone()]),
                &2
            ),
            Err(Ok(Error::InvalidGovernance))
        );
        assert_eq!(
            vault.try_schedule_token_change(
                &second,
                &true,
                &Vec::from_array(&env, [admin.clone()])
            ),
            Err(Ok(Error::GovernanceNotConfigured))
        );
        vault.configure_governance(&Vec::from_array(&env, [admin.clone(), second.clone()]), &2);
        assert_eq!(
            vault.try_configure_governance(&Vec::from_array(&env, [admin, second]), &2),
            Err(Ok(Error::GovernanceAlreadyConfigured))
        );
    }

    #[test]
    fn recipient_update_waits_for_all_requests_created_during_review() {
        let c = setup();
        let vault = StellocVaultClient::new(&c.env, &c.contract_id);
        create_allocation(&c, 100);
        deposit_into_allocation(&c, 1, 50);
        let next = Address::generate(&c.env);
        let ready = vault.schedule_recipient_change(&1, &Vec::from_array(&c.env, [next.clone()]));
        let pending = vault.request_payment(
            &1,
            &c.recipient,
            &20,
            &BytesN::from_array(&c.env, &[36; 32]),
        );
        c.env.ledger().set_sequence_number(ready);
        assert_eq!(
            vault.try_apply_recipient_change(&1),
            Err(Ok(Error::ReservationsOutstanding))
        );
        assert_eq!(
            vault.get_allocation(&1).allowed_recipients,
            Vec::from_array(&c.env, [c.recipient.clone()])
        );
        vault.cancel_payment(&pending);
        vault.apply_recipient_change(&1);
        assert_eq!(
            vault.get_allocation(&1).allowed_recipients,
            Vec::from_array(&c.env, [next])
        );
    }

    #[test]
    fn governance_requires_independent_threshold_signers_and_consent() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        assert_eq!(client.get_governance().threshold, 2);
        assert_eq!(client.get_governance().version, 1);
        assert_eq!(
            client.try_set_token_allowed(
                &context.token,
                &false,
                &Vec::from_array(&context.env, [context.owner.clone()])
            ),
            Err(Ok(Error::InsufficientGovernanceApprovals))
        );
        assert_eq!(
            client.try_set_token_allowed(
                &context.token,
                &false,
                &Vec::from_array(&context.env, [context.owner.clone(), context.owner.clone()])
            ),
            Err(Ok(Error::InvalidGovernance))
        );
        assert_eq!(
            client.try_set_token_allowed(
                &context.token,
                &false,
                &Vec::from_array(
                    &context.env,
                    [context.owner.clone(), Address::generate(&context.env)]
                )
            ),
            Err(Ok(Error::UnauthorizedGovernanceSigner))
        );
        assert!(client.is_token_allowed(&context.token));
        let ready = client.schedule_token_change(&context.token, &false, &quorum(&context));
        context.env.ledger().set_sequence_number(ready);
        client.set_token_allowed(&context.token, &false, &quorum(&context));
        assert!(!client.is_token_allowed(&context.token));
        // mock_all_auths authorizes this call; explicit signer roots are tested separately.
        assert_eq!(client.get_governance().threshold, 2);
    }

    #[test]
    fn bootstrap_rejects_duplicate_signers_and_single_key_quorums() {
        let env = Env::default();
        env.mock_all_auths();
        let id = env.register(StellocVault, ());
        let client = StellocVaultClient::new(&env, &id);
        let admin = Address::generate(&env);
        let second = Address::generate(&env);
        client.initialize(&admin);
        assert_eq!(
            client.try_set_token_allowed(&second, &true, &Vec::from_array(&env, [admin.clone()])),
            Err(Ok(Error::GovernanceNotConfigured))
        );
        assert_eq!(
            client.try_configure_governance(
                &Vec::from_array(&env, [admin.clone(), admin.clone()]),
                &2
            ),
            Err(Ok(Error::InvalidGovernance))
        );
        assert_eq!(
            client.try_configure_governance(
                &Vec::from_array(&env, [admin.clone(), second.clone()]),
                &1
            ),
            Err(Ok(Error::InvalidGovernance))
        );
        client.configure_governance(&Vec::from_array(&env, [admin.clone(), second.clone()]), &2);
        assert_eq!(
            client.try_configure_governance(&Vec::from_array(&env, [admin, second]), &2),
            Err(Ok(Error::GovernanceAlreadyConfigured))
        );
    }

    #[test]
    fn governance_rotation_removes_the_old_signer_without_relying_on_it_again() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        let replacement = Address::generate(&context.env);
        let next = Vec::from_array(
            &context.env,
            [replacement.clone(), context.guardian.clone()],
        );
        client.rotate_governance(&next, &2, &quorum(&context));
        assert_eq!(client.get_governance().version, 2);
        assert_eq!(
            client.try_set_token_allowed(&context.token, &false, &quorum(&context)),
            Err(Ok(Error::UnauthorizedGovernanceSigner))
        );
        let ready = client.schedule_token_change(&context.token, &false, &next);
        context.env.ledger().set_sequence_number(ready);
        client.set_token_allowed(&context.token, &false, &next);
        assert!(!client.is_token_allowed(&context.token));
    }

    #[test]
    fn roles_rotate_with_pending_requests_invalidated_and_refund_destination_unchanged() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        create_allocation(&context, 100);
        deposit_into_allocation(&context, 1, 100);
        let payment = client.request_payment(
            &1,
            &context.recipient,
            &30,
            &BytesN::from_array(&context.env, &[13; 32]),
        );
        client.approve_payment(&payment);
        let pending = client.request_payment(
            &1,
            &context.recipient,
            &20,
            &BytesN::from_array(&context.env, &[15; 32]),
        );
        let new_owner = Address::generate(&context.env);
        let new_approver = Address::generate(&context.env);
        client.rotate_allocation_roles(&1, &new_owner, &new_approver, &quorum(&context));
        let allocation = client.get_allocation(&1);
        assert_eq!(allocation.owner, new_owner);
        assert_eq!(allocation.approver, new_approver);
        assert_eq!(allocation.refund_address, context.refund_address);
        assert_eq!(client.get_allocation(&1).balance, 100);
        assert_eq!(
            client.try_approve_payment(&payment),
            Err(Ok(Error::PaymentAlreadyApproved))
        );
        assert_eq!(
            client.try_approve_payment(&pending),
            Err(Ok(Error::PaymentRevoked))
        );
        assert_eq!(
            client.try_execute_payment(&payment),
            Err(Ok(Error::PaymentRevoked))
        );
        assert_eq!(
            client.try_rotate_allocation_roles(&1, &new_owner, &new_owner, &quorum(&context)),
            Err(Ok(Error::RoleRotationInvalid))
        );
        let replacement = client.request_payment(
            &1,
            &context.recipient,
            &30,
            &BytesN::from_array(&context.env, &[14; 32]),
        );
        assert_eq!(context.env.auths()[0].0, new_owner);
        client.approve_payment(&replacement);
        assert_eq!(context.env.auths()[0].0, new_approver);
        client.execute_payment(&replacement);
        assert_eq!(client.get_allocation(&1).balance, 70);
    }

    #[test]
    fn state_machine_rejects_every_transition_not_in_the_matrix() {
        let states = [
            AllocationState::Created,
            AllocationState::Configured,
            AllocationState::Funded,
            AllocationState::Active,
            AllocationState::Paused,
            AllocationState::Expired,
            AllocationState::Closed,
            AllocationState::Refunded,
        ];
        let permitted = [
            (0, 1),
            (1, 2),
            (2, 3),
            (1, 4),
            (2, 4),
            (3, 4),
            (4, 1),
            (4, 3),
            (1, 5),
            (2, 5),
            (3, 5),
            (4, 5),
            (5, 7),
            (1, 6),
            (3, 6),
            (5, 6),
        ];
        for (i, from) in states.iter().enumerate() {
            for (j, to) in states.iter().enumerate() {
                let valid = permitted.contains(&(i, j));
                assert_eq!(
                    StellocVault::can_transition(*from, *to),
                    valid,
                    "transition {i} -> {j} accepted incorrectly"
                );
            }
        }
    }

    #[test]
    fn pause_resume_expiry_and_reclaim_follow_the_lifecycle() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        create_allocation_with_expiry(&context, 1, 100, 10);
        assert_eq!(client.get_allocation_state(&1), AllocationState::Configured);
        let prior_events = context.env.events().all().events().len();
        client.pause_allocation(&1, &quorum(&context));
        assert!(context.env.events().all().events().len() > prior_events);
        assert_eq!(client.get_allocation_state(&1), AllocationState::Paused);
        assert_eq!(
            client.try_deposit(&1, &context.owner, &1),
            Err(Ok(Error::AllocationPaused))
        );
        client.resume_allocation(&1, &quorum(&context));
        assert_eq!(client.get_allocation_state(&1), AllocationState::Configured);
        deposit_into_allocation(&context, 1, 50);
        assert_eq!(client.get_allocation_state(&1), AllocationState::Active);
        client.pause_allocation(&1, &quorum(&context));
        assert_eq!(client.get_allocation_state(&1), AllocationState::Paused);
        assert_eq!(
            client.try_close_allocation(&1),
            Err(Ok(Error::InsufficientAllocationBalance))
        );
        context.env.ledger().set_sequence_number(11);
        assert_eq!(client.get_allocation_state(&1), AllocationState::Expired);
        assert_eq!(client.sync_allocation_state(&1), AllocationState::Expired);
        assert_eq!(client.reclaim_expired(&1), 50);
        assert_eq!(client.get_allocation_state(&1), AllocationState::Refunded);
        assert_eq!(client.get_allocation(&1).balance, 0);
        assert_eq!(
            client.try_resume_allocation(&1, &quorum(&context)),
            Err(Ok(Error::InvalidStateTransition))
        );
        assert_eq!(
            client.try_deposit(&1, &context.owner, &1),
            Err(Ok(Error::AllocationClosed))
        );
    }

    #[test]
    fn zero_balance_allocation_can_close_without_locking_any_funds() {
        let context = setup();
        let client = StellocVaultClient::new(&context.env, &context.contract_id);
        create_allocation(&context, 100);
        client.close_allocation(&1);
        assert_eq!(client.get_allocation_state(&1), AllocationState::Closed);
        assert_eq!(
            client.try_close_allocation(&1),
            Err(Ok(Error::InvalidStateTransition))
        );
        assert_eq!(
            client.try_request_payment(
                &1,
                &context.recipient,
                &1,
                &BytesN::from_array(&context.env, &[12; 32])
            ),
            Err(Ok(Error::AllocationClosed))
        );
    }
    // A deliberately non-compliant token fixture: it advertises the standard
    // decimals/balance interface, but can silently skip or short-pay transfers.
    #[contract]
    struct AdversarialToken;

    #[contractimpl]
    impl AdversarialToken {
        pub fn initialize(env: Env, decimals: u32) {
            env.storage()
                .instance()
                .set(&soroban_sdk::symbol_short!("decimals"), &decimals);
        }

        pub fn decimals(env: Env) -> u32 {
            env.storage()
                .instance()
                .get(&soroban_sdk::symbol_short!("decimals"))
                .unwrap()
        }

        pub fn balance(env: Env, owner: Address) -> i128 {
            env.storage().persistent().get(&owner).unwrap_or(0)
        }

        pub fn mint(env: Env, recipient: Address, amount: i128) {
            let before = Self::balance(env.clone(), recipient.clone());
            env.storage()
                .persistent()
                .set(&recipient, &before.checked_add(amount).unwrap());
        }

        pub fn set_mode(env: Env, mode: u32) {
            env.storage()
                .instance()
                .set(&soroban_sdk::symbol_short!("mode"), &mode);
        }

        pub fn transfer(env: Env, from: Address, to: Address, amount: i128) {
            from.require_auth();
            let mode: u32 = env
                .storage()
                .instance()
                .get(&soroban_sdk::symbol_short!("mode"))
                .unwrap_or(0);
            if mode == 1 {
                // A silently ignored transfer must not be credited by Stelloc.
                return;
            }
            let from_before = Self::balance(env.clone(), from.clone());
            let to_before = Self::balance(env.clone(), to.clone());
            let sent = if mode == 2 { amount - 1 } else { amount };
            env.storage()
                .persistent()
                .set(&from, &from_before.checked_sub(amount).unwrap());
            env.storage()
                .persistent()
                .set(&to, &to_before.checked_add(sent).unwrap());
        }
    }

    fn register_adversarial_token(context: &TestContext, decimals: u32) -> Address {
        let token = context.env.register(AdversarialToken, ());
        AdversarialTokenClient::new(&context.env, &token).initialize(&decimals);
        let initial = context.env.ledger().sequence();
        let vault = StellocVaultClient::new(&context.env, &context.contract_id);
        let ready = vault.schedule_token_change(&token, &true, &quorum(context));
        context.env.ledger().set_sequence_number(ready);
        vault.set_token_allowed(&token, &true, &quorum(context));
        context.env.ledger().set_sequence_number(initial);
        token
    }

    fn create_token_allocation(context: &TestContext, token: &Address, id: u64, limit: i128) {
        StellocVaultClient::new(&context.env, &context.contract_id).create_allocation(
            &AllocationPolicy {
                id,
                owner: context.owner.clone(),
                approver: context.approver.clone(),
                refund_address: context.refund_address.clone(),
                token: token.clone(),
                per_payment_limit: limit,
                expires_at_ledger: 100,
                allowed_recipients: Vec::from_array(&context.env, [context.recipient.clone()]),
            },
        );
    }

    #[test]
    fn rejects_unrecoverable_refund_destinations_and_never_expiring_ledger() {
        let context = setup();
        let vault = StellocVaultClient::new(&context.env, &context.contract_id);
        let mut policy = AllocationPolicy {
            id: 55,
            owner: context.owner.clone(),
            approver: context.approver.clone(),
            refund_address: context.contract_id.clone(),
            token: context.token.clone(),
            per_payment_limit: 1,
            expires_at_ledger: 100,
            allowed_recipients: Vec::from_array(&context.env, [context.recipient.clone()]),
        };
        assert_eq!(
            vault.try_create_allocation(&policy),
            Err(Ok(Error::InvalidRefundDestination))
        );
        policy.refund_address = context.refund_address.clone();
        policy.expires_at_ledger = u32::MAX;
        assert_eq!(
            vault.try_create_allocation(&policy),
            Err(Ok(Error::ExpiryNotInFuture))
        );
        assert_eq!(
            vault.try_get_allocation(&55),
            Err(Ok(Error::AllocationNotFound))
        );
    }

    #[test]
    fn revoked_tokens_cannot_fund_but_existing_liabilities_can_settle_and_refund() {
        let context = setup();
        let vault = StellocVaultClient::new(&context.env, &context.contract_id);
        let asset = StellarAssetClient::new(&context.env, &context.token);
        let token = token::Client::new(&context.env, &context.token);
        create_allocation_with_expiry(&context, 1, 100, 40);
        deposit_into_allocation(&context, 1, 100);
        assert_eq!(vault.get_token_decimals(&context.token), 7);
        let payment = vault.request_payment(
            &1,
            &context.recipient,
            &25,
            &BytesN::from_array(&context.env, &[41; 32]),
        );
        let ready = vault.schedule_token_change(&context.token, &false, &quorum(&context));
        context.env.ledger().set_sequence_number(ready);
        vault.set_token_allowed(&context.token, &false, &quorum(&context));
        assert!(!vault.is_token_allowed(&context.token));
        assert_eq!(
            vault.try_get_token_decimals(&context.token),
            Err(Ok(Error::TokenNotAllowed))
        );
        asset.mint(&context.owner, &10);
        assert_eq!(
            vault.try_deposit(&1, &context.owner, &10),
            Err(Ok(Error::TokenNotAllowed))
        );
        vault.approve_payment(&payment);
        vault.execute_payment(&payment);
        assert_eq!(token.balance(&context.recipient), 25);
        context.env.ledger().set_sequence_number(41);
        assert_eq!(vault.reclaim_expired(&1), 75);
        assert_eq!(token.balance(&context.refund_address), 75);
        assert_eq!(token.balance(&context.contract_id), 0);
    }

    #[test]
    fn unavailable_approver_or_recipient_never_blocks_precommitted_expiry_refunds() {
        let context = setup();
        let vault = StellocVaultClient::new(&context.env, &context.contract_id);
        let token = token::Client::new(&context.env, &context.token);
        create_allocation_with_expiry(&context, 1, 100, 20);
        deposit_into_allocation(&context, 1, 100);
        let pending = vault.request_payment(
            &1,
            &context.recipient,
            &30,
            &BytesN::from_array(&context.env, &[42; 32]),
        );
        // The request remains unapproved; it has no signers available at expiry.
        context.env.ledger().set_sequence_number(21);

        assert_eq!(vault.reclaim_expired(&1), 100);
        // This must be captured immediately: SDK 30 exposes only the previous
        // invocation's events, and subsequent balance/getters overwrite them.
        assert!(!context.env.events().all().events().is_empty());
        assert!(context.env.auths().is_empty());
        assert_eq!(token.balance(&context.refund_address), 100);
        assert_eq!(vault.get_allocation_accounting(&1).reserved, 0);
        assert_eq!(vault.get_allocation_state(&1), AllocationState::Refunded);

        assert_eq!(
            vault.try_execute_payment(&pending),
            Err(Ok(Error::PaymentNotApproved))
        );
    }

    #[test]
    fn exact_expiry_ledger_is_inclusive_and_next_ledger_is_closed() {
        let context = setup();
        let vault = StellocVaultClient::new(&context.env, &context.contract_id);
        create_allocation_with_expiry(&context, 1, 10, 15);
        deposit_into_allocation(&context, 1, 10);
        context.env.ledger().set_sequence_number(14);
        let payment = vault.request_payment(
            &1,
            &context.recipient,
            &3,
            &BytesN::from_array(&context.env, &[43; 32]),
        );
        context.env.ledger().set_sequence_number(15);
        vault.approve_payment(&payment);
        vault.execute_payment(&payment);
        assert_eq!(
            vault.try_reclaim_expired(&1),
            Err(Ok(Error::AllocationNotExpired))
        );
        assert_eq!(vault.get_allocation_state(&1), AllocationState::Active);
        context.env.ledger().set_sequence_number(16);
        assert_eq!(vault.get_allocation_state(&1), AllocationState::Expired);
        assert_eq!(
            vault.try_request_payment(
                &1,
                &context.recipient,
                &1,
                &BytesN::from_array(&context.env, &[44; 32]),
            ),
            Err(Ok(Error::AllocationExpired))
        );
        assert_eq!(
            vault.try_deposit(&1, &context.owner, &1),
            Err(Ok(Error::AllocationExpired))
        );

        assert_eq!(vault.sync_allocation_state(&1), AllocationState::Expired);
        // The SDK 30 event snapshot covers only this invocation.
        assert!(!context.env.events().all().events().is_empty());
        assert_eq!(vault.reclaim_expired(&1), 7);
        assert_eq!(vault.get_allocation_state(&1), AllocationState::Refunded);
    }

    #[test]
    fn token_registry_rejects_non_token_contracts_and_unsafe_decimals() {
        let context = setup();
        let vault = StellocVaultClient::new(&context.env, &context.contract_id);
        let rogue = context.env.register(TestAccount, ());
        let ready = vault.schedule_token_change(&rogue, &true, &quorum(&context));
        context.env.ledger().set_sequence_number(ready);
        assert_eq!(
            vault.try_set_token_allowed(&rogue, &true, &quorum(&context)),
            Err(Ok(Error::IncompatibleToken))
        );
        assert!(!vault.is_token_allowed(&rogue));
        // A failed compatibility check cannot consume the approved schedule.
        assert_eq!(
            vault.try_set_token_allowed(&rogue, &true, &quorum(&context)),
            Err(Ok(Error::IncompatibleToken))
        );

        let future = context.env.register(AdversarialToken, ());
        AdversarialTokenClient::new(&context.env, &future).initialize(&19);
        let ready = vault.schedule_token_change(&future, &true, &quorum(&context));
        context.env.ledger().set_sequence_number(ready);
        assert_eq!(
            vault.try_set_token_allowed(&future, &true, &quorum(&context)),
            Err(Ok(Error::UnsupportedTokenDecimals))
        );
        assert!(!vault.is_token_allowed(&future));
    }

    #[test]
    fn fractional_precision_never_rounds_a_raw_unit_up_to_the_spending_limit() {
        for decimals in [0_u32, 6, 7, 18] {
            let context = setup();
            let vault = StellocVaultClient::new(&context.env, &context.contract_id);
            let token_id = register_adversarial_token(&context, decimals);
            let token = AdversarialTokenClient::new(&context.env, &token_id);
            assert_eq!(vault.get_token_decimals(&token_id), decimals);
            create_token_allocation(&context, &token_id, 70, 2);
            token.mint(&context.owner, &5);
            vault.deposit(&70, &context.owner, &5);
            assert_eq!(
                vault.try_request_payment(
                    &70,
                    &context.recipient,
                    &3,
                    &BytesN::from_array(&context.env, &[45; 32]),
                ),
                Err(Ok(Error::PaymentLimitExceeded))
            );
            assert_eq!(
                vault.try_request_payment(
                    &70,
                    &context.recipient,
                    &0,
                    &BytesN::from_array(&context.env, &[46; 32]),
                ),
                Err(Ok(Error::InvalidAmount))
            );
            let payment = vault.request_payment(
                &70,
                &context.recipient,
                &2,
                &BytesN::from_array(&context.env, &[47; 32]),
            );
            vault.approve_payment(&payment);
            vault.execute_payment(&payment);
            assert_eq!(token.balance(&context.recipient), 2);
            assert_eq!(vault.get_allocation(&70).balance, 3);
        }
    }

    #[test]
    fn hostile_token_noop_deposit_fails_without_crediting_a_balance() {
        let context = setup();
        let vault = StellocVaultClient::new(&context.env, &context.contract_id);
        let token_id = register_adversarial_token(&context, 7);
        let token = AdversarialTokenClient::new(&context.env, &token_id);
        create_token_allocation(&context, &token_id, 72, 100);
        token.mint(&context.owner, &100);
        token.set_mode(&1);
        assert_eq!(
            vault.try_deposit(&72, &context.owner, &50),
            Err(Ok(Error::UnexpectedTokenBalance))
        );
        assert_eq!(vault.get_allocation(&72).balance, 0);
        assert_eq!(vault.get_allocation_accounting(&72).funded, 0);
        assert_eq!(token.balance(&context.owner), 100);
        assert_eq!(token.balance(&context.contract_id), 0);
    }

    #[test]
    fn hostile_token_short_payment_rolls_back_transfer_and_accounting() {
        let context = setup();
        let vault = StellocVaultClient::new(&context.env, &context.contract_id);
        let token_id = register_adversarial_token(&context, 7);
        let token = AdversarialTokenClient::new(&context.env, &token_id);
        create_token_allocation(&context, &token_id, 73, 100);
        token.mint(&context.owner, &100);
        vault.deposit(&73, &context.owner, &100);
        let payment = vault.request_payment(
            &73,
            &context.recipient,
            &40,
            &BytesN::from_array(&context.env, &[48; 32]),
        );
        vault.approve_payment(&payment);
        token.set_mode(&2);
        assert_eq!(
            vault.try_execute_payment(&payment),
            Err(Ok(Error::UnexpectedTokenBalance))
        );
        assert!(!vault.get_payment(&payment).executed);
        assert_eq!(vault.get_allocation(&73).balance, 100);
        assert_eq!(vault.get_allocation_accounting(&73).reserved, 40);
        assert_eq!(token.balance(&context.contract_id), 100);
        assert_eq!(token.balance(&context.recipient), 0);
        token.set_mode(&0);
        vault.execute_payment(&payment);
        assert_eq!(token.balance(&context.recipient), 40);
    }

    #[test]
    fn hostile_token_short_refund_cannot_finalize_recovery() {
        let context = setup();
        let vault = StellocVaultClient::new(&context.env, &context.contract_id);
        let token_id = register_adversarial_token(&context, 7);
        let token = AdversarialTokenClient::new(&context.env, &token_id);
        create_token_allocation(&context, &token_id, 74, 100);
        token.mint(&context.owner, &80);
        vault.deposit(&74, &context.owner, &80);
        context.env.ledger().set_sequence_number(101);
        token.set_mode(&2);
        assert_eq!(
            vault.try_reclaim_expired(&74),
            Err(Ok(Error::UnexpectedTokenBalance))
        );
        assert_eq!(vault.get_allocation(&74).balance, 80);
        assert_eq!(vault.get_allocation_accounting(&74).refunded, 0);
        assert_eq!(token.balance(&context.refund_address), 0);
        token.set_mode(&0);
        assert_eq!(vault.reclaim_expired(&74), 80);
        assert_eq!(token.balance(&context.refund_address), 80);
    }

    // Issues #30–#31: explicit authorization proofs (not mock_all_auths alone).
    #[test]
    fn scoped_authorization_rejects_impersonation_and_argument_substitution() {
        use soroban_sdk::{
            testutils::{MockAuth, MockAuthInvoke},
            IntoVal,
        };
        let c = setup();
        let vault = StellocVaultClient::new(&c.env, &c.contract_id);
        let policy = AllocationPolicy {
            id: 201,
            owner: c.owner.clone(),
            approver: c.approver.clone(),
            refund_address: c.refund_address.clone(),
            token: c.token.clone(),
            per_payment_limit: 100,
            expires_at_ledger: 500,
            allowed_recipients: Vec::from_array(&c.env, [c.recipient.clone()]),
        };
        // Neither no signature nor a valid signature for a different principal
        // can satisfy the exact root invocation.
        assert!(vault
            .mock_auths(&[])
            .try_create_allocation(&policy)
            .is_err());
        let foreign = Address::generate(&c.env);
        assert!(vault
            .mock_auths(&[MockAuth {
                address: &foreign,
                invoke: &MockAuthInvoke {
                    contract: &c.contract_id,
                    fn_name: "create_allocation",
                    args: (&policy,).into_val(&c.env),
                    sub_invokes: &[],
                },
            }])
            .try_create_allocation(&policy)
            .is_err());
        assert!(vault.try_get_allocation(&201).is_err());

        vault
            .mock_auths(&[MockAuth {
                address: &c.owner,
                invoke: &MockAuthInvoke {
                    contract: &c.contract_id,
                    fn_name: "create_allocation",
                    args: (&policy,).into_val(&c.env),
                    sub_invokes: &[],
                },
            }])
            .create_allocation(&policy);
        assert_eq!(vault.get_allocation(&201).per_payment_limit, 100);

        let mut changed = policy.clone();
        changed.id = 202;
        changed.per_payment_limit = 99;
        // A signature scoped to an earlier invocation cannot authorize changed
        // recipient, ID, limit, signer or contract arguments.
        assert!(vault
            .mock_auths(&[MockAuth {
                address: &c.owner,
                invoke: &MockAuthInvoke {
                    contract: &c.contract_id,
                    fn_name: "create_allocation",
                    args: (&policy,).into_val(&c.env),
                    sub_invokes: &[],
                },
            }])
            .try_create_allocation(&changed)
            .is_err());
        assert!(vault.try_get_allocation(&202).is_err());
    }

    #[test]
    fn governance_requires_authentication_of_each_independent_quorum_signer() {
        use soroban_sdk::{
            testutils::{MockAuth, MockAuthInvoke},
            IntoVal,
        };
        let c = setup();
        let vault = StellocVaultClient::new(&c.env, &c.contract_id);
        let approvals = quorum(&c);
        let invoke = MockAuthInvoke {
            contract: &c.contract_id,
            fn_name: "emergency_pause",
            args: (&approvals,).into_val(&c.env),
            sub_invokes: &[],
        };
        assert!(vault
            .mock_auths(&[MockAuth {
                address: &c.owner,
                invoke: &invoke,
            }])
            .try_emergency_pause(&approvals)
            .is_err());
        assert!(!vault.vault_paused());
        vault
            .mock_auths(&[
                MockAuth {
                    address: &c.owner,
                    invoke: &invoke,
                },
                MockAuth {
                    address: &c.guardian,
                    invoke: &invoke,
                },
            ])
            .emergency_pause(&approvals);
        assert!(vault.vault_paused());
        // mock_auths checks both exact signer roots; introspection via env.auths()
        // only records mock_all_auths and is not a reliable mock_auths count.
        assert_eq!(vault.get_governance().threshold, 2);
    }

    #[test]
    fn requester_cannot_sign_as_payment_approver() {
        use soroban_sdk::{
            testutils::{MockAuth, MockAuthInvoke},
            IntoVal,
        };
        let c = setup();
        let vault = StellocVaultClient::new(&c.env, &c.contract_id);
        create_allocation(&c, 100);
        deposit_into_allocation(&c, 1, 80);
        let payment = vault.request_payment(
            &1,
            &c.recipient,
            &25,
            &BytesN::from_array(&c.env, &[51; 32]),
        );
        let invoke = MockAuthInvoke {
            contract: &c.contract_id,
            fn_name: "approve_payment",
            args: (&payment,).into_val(&c.env),
            sub_invokes: &[],
        };
        assert!(vault.mock_auths(&[]).try_approve_payment(&payment).is_err());
        assert!(vault
            .mock_auths(&[MockAuth {
                address: &c.owner,
                invoke: &invoke,
            }])
            .try_approve_payment(&payment)
            .is_err());
        assert!(!vault.get_payment(&payment).approved);
        vault
            .mock_auths(&[MockAuth {
                address: &c.approver,
                invoke: &invoke,
            }])
            .approve_payment(&payment);
        assert!(vault.get_payment(&payment).approved);
    }

    #[test]
    fn allocation_policy_change_auth_requires_owner_and_separate_approver() {
        use soroban_sdk::{
            testutils::{MockAuth, MockAuthInvoke},
            IntoVal,
        };
        let c = setup();
        let vault = StellocVaultClient::new(&c.env, &c.contract_id);
        create_allocation(&c, 100);
        let recipients = Vec::from_array(&c.env, [Address::generate(&c.env)]);
        let invoke = MockAuthInvoke {
            contract: &c.contract_id,
            fn_name: "schedule_recipient_change",
            args: (&1_u64, &recipients).into_val(&c.env),
            sub_invokes: &[],
        };
        assert!(vault
            .mock_auths(&[MockAuth {
                address: &c.owner,
                invoke: &invoke,
            }])
            .try_schedule_recipient_change(&1, &recipients)
            .is_err());
        assert!(vault
            .mock_auths(&[MockAuth {
                address: &c.approver,
                invoke: &invoke,
            }])
            .try_schedule_recipient_change(&1, &recipients)
            .is_err());
        let scheduled = vault
            .mock_auths(&[
                MockAuth {
                    address: &c.owner,
                    invoke: &invoke,
                },
                MockAuth {
                    address: &c.approver,
                    invoke: &invoke,
                },
            ])
            .schedule_recipient_change(&1, &recipients);
        assert!(scheduled >= c.env.ledger().sequence() + MIN_GOVERNANCE_DELAY);
    }

    /// Every signer-protected entry point must reject a properly formed invocation
    /// when no matching Soroban authorization entry has been supplied.
    /// The nested Err(Err(_)) checks distinguish host auth failures from a
    /// predictable business-rule Err(Ok(Error::...)) on invalid inputs.
    #[test]
    fn privileged_entrypoints_are_not_publicly_invokable() {
        macro_rules! denied {
            ($call:expr) => {
                assert!(
                    matches!($call, Err(Err(_))),
                    "a privileged method accepted missing auth or failed for another reason"
                );
            };
        }
        // Bootstrap and initial configuration on an otherwise empty vault.
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register(StellocVault, ());
        let vault = StellocVaultClient::new(&env, &contract_id);
        let admin = Address::generate(&env);
        let guardian = Address::generate(&env);
        denied!(vault.mock_auths(&[]).try_initialize(&admin));
        vault.initialize(&admin);
        let signers = Vec::from_array(&env, [admin.clone(), guardian]);
        denied!(vault.mock_auths(&[]).try_configure_governance(&signers, &2));

        let c = setup();
        let vault = StellocVaultClient::new(&c.env, &c.contract_id);
        create_allocation(&c, 100);
        deposit_into_allocation(&c, 1, 75);
        let payment = vault.request_payment(
            &1,
            &c.recipient,
            &25,
            &BytesN::from_array(&c.env, &[63; 32]),
        );
        // A second empty allocation enables checking the close authority.
        create_allocation_with_expiry(&c, 2, 50, 500);
        let new_owner = Address::generate(&c.env);
        let new_approver = Address::generate(&c.env);
        let next_recipients = Vec::from_array(&c.env, [Address::generate(&c.env)]);
        let next_policy = vault.get_approval_policy_for(&1);
        let signers = quorum(&c);

        denied!(vault
            .mock_auths(&[])
            .try_rotate_governance(&signers, &2, &signers));
        denied!(vault.mock_auths(&[]).try_rotate_allocation_roles(
            &1,
            &new_owner,
            &new_approver,
            &signers
        ));
        denied!(vault.mock_auths(&[]).try_pause_allocation(&1, &signers));
        denied!(vault.mock_auths(&[]).try_resume_allocation(&1, &signers));
        denied!(vault.mock_auths(&[]).try_close_allocation(&2));
        denied!(vault.mock_auths(&[]).try_emergency_pause(&signers));
        denied!(vault.mock_auths(&[]).try_emergency_unpause(&signers));

        denied!(vault
            .mock_auths(&[])
            .try_schedule_token_change(&c.token, &false, &signers));
        denied!(vault
            .mock_auths(&[])
            .try_cancel_token_change(&c.token, &signers));
        denied!(vault
            .mock_auths(&[])
            .try_set_token_allowed(&c.token, &false, &signers));
        denied!(vault
            .mock_auths(&[])
            .try_schedule_recipient_change(&1, &next_recipients));
        denied!(vault.mock_auths(&[]).try_apply_recipient_change(&1));
        denied!(vault.mock_auths(&[]).try_cancel_recipient_change(&1));
        denied!(vault
            .mock_auths(&[])
            .try_schedule_approval_policy(&1, &next_policy));
        denied!(vault.mock_auths(&[]).try_apply_approval_policy(&1));
        denied!(vault.mock_auths(&[]).try_cancel_approval_policy(&1));

        let policy = AllocationPolicy {
            id: 3,
            owner: c.owner.clone(),
            approver: c.approver.clone(),
            refund_address: c.refund_address.clone(),
            token: c.token.clone(),
            per_payment_limit: 80,
            expires_at_ledger: 500,
            allowed_recipients: Vec::from_array(&c.env, [c.recipient.clone()]),
        };
        denied!(vault.mock_auths(&[]).try_create_allocation(&policy));
        denied!(vault.mock_auths(&[]).try_deposit(&1, &c.owner, &1));
        denied!(vault.mock_auths(&[]).try_request_payment(
            &1,
            &c.recipient,
            &1,
            &BytesN::from_array(&c.env, &[64; 32]),
        ));
        denied!(vault.mock_auths(&[]).try_approve_payment(&payment));
        denied!(vault
            .mock_auths(&[])
            .try_approve_payment_by(&payment, &c.approver));
        denied!(vault
            .mock_auths(&[])
            .try_reject_payment(&payment, &c.approver));
        denied!(vault.mock_auths(&[]).try_cancel_payment(&payment));
        // Public reads, keeper sync, settlement and expiry recovery are
        // intentionally not asserted to require signatures.
        assert!(!vault.get_payment(&payment).approved);
        assert_eq!(vault.get_allocation(&1).balance, 75);
    }

    // #34: Native-host CPU/memory benchmarks are regression signals only:
    // actual Wasm resources, footprint and transaction fees require RPC simulation.
    #[test]
    fn resource_metered_allocation_payment_and_worst_case_policy() {
        let c = setup();
        let vault = StellocVaultClient::new(&c.env, &c.contract_id);
        let sample = |name: &str, operation: &mut dyn FnMut()| {
            c.env.cost_estimate().budget().reset_tracker();
            operation();
            let cpu = c.env.cost_estimate().budget().cpu_instruction_cost();
            let memory = c.env.cost_estimate().budget().memory_bytes_cost();
            let resources = c.env.cost_estimate().resources();
            let estimated_fee = c.env.cost_estimate().fee().total;
            std::println!(
                "BENCH|{}|{}|{}|{}|{}|{}|{}|{}|{}",
                name,
                cpu,
                memory,
                resources.memory_read_entries,
                resources.write_entries,
                resources.disk_read_bytes,
                resources.write_bytes,
                resources.contract_events_size_bytes,
                estimated_fee,
            );
            assert!(cpu > 0, "unmetered benchmark {}", name);
            assert!(cpu < 100_000_000, "CPU budget exceeded in {}", name);
            assert!(memory < 64_000_000, "memory budget exceeded in {}", name);
        };
        sample("create-allocation", &mut || create_allocation(&c, 100));
        sample("deposit", &mut || deposit_into_allocation(&c, 1, 100));
        let mut payment = 0_u64;
        sample("request-payment", &mut || {
            payment = vault.request_payment(
                &1,
                &c.recipient,
                &25,
                &BytesN::from_array(&c.env, &[52; 32]),
            );
        });
        sample("approve-payment", &mut || vault.approve_payment(&payment));
        sample("execute-payment", &mut || vault.execute_payment(&payment));
        let mut recipients = Vec::new(&c.env);
        for _ in 0..MAX_ALLOWED_RECIPIENTS {
            recipients.push_back(Address::generate(&c.env));
        }
        let policy = AllocationPolicy {
            id: 202,
            owner: c.owner.clone(),
            approver: c.approver.clone(),
            refund_address: c.refund_address.clone(),
            token: c.token.clone(),
            per_payment_limit: 100,
            expires_at_ledger: 500,
            allowed_recipients: recipients,
        };
        sample("max-recipients-allocation", &mut || {
            vault.create_allocation(&policy)
        });
    }
}
