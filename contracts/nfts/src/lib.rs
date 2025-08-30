#![no_std]
use soroban_sdk::{
    contract, contractimpl, contracttype, Address, Env, String, Symbol, Vec,
    symbol_short, Map, panic_with_error
};

// Errores del contrato NFT
#[contracttype]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum NFTError {
    AlreadyInitialized = 1,
    Unauthorized = 2,
    TierNotFound = 3,
    TierAlreadyExists = 4,
    CallerNotAuthorized = 5,
}

impl From<NFTError> for soroban_sdk::Error {
    fn from(error: NFTError) -> Self {
        soroban_sdk::Error::from_type_and_code(
            soroban_sdk::xdr::ScErrorType::Contract,
            soroban_sdk::xdr::ScErrorCode::try_from(error as i32).unwrap(),
        )
    }
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NFTMetadata {
    pub name: String,
    pub tier: String,
    pub trips_required: u32,
    pub image_uri: String,
    pub description: String,
}

const ADMIN: Symbol = symbol_short!("admin");
const METADATA: Symbol = symbol_short!("metadata");
const OWNED_NFTS: Symbol = symbol_short!("owned");
const AUTHORIZED_CONTRACTS: Symbol = symbol_short!("auth_cont");

#[contract]
pub struct NFTContract;

#[contractimpl]
impl NFTContract {
    
    /// Inicializa el contrato NFT
    pub fn initialize(env: Env, admin: Address) {
        admin.require_auth();
        
        if env.storage().instance().has(&ADMIN) {
            panic_with_error!(&env, NFTError::AlreadyInitialized);
        }
        
        env.storage().instance().set(&ADMIN, &admin);
        
        // Inicializar mapas vacíos
        let empty_metadata: Map<String, NFTMetadata> = Map::new(&env);
        let empty_owned: Map<Address, Vec<NFTMetadata>> = Map::new(&env);
        let empty_authorized: Vec<Address> = Vec::new(&env);
        
        env.storage().persistent().set(&METADATA, &empty_metadata);
        env.storage().persistent().set(&OWNED_NFTS, &empty_owned);
        env.storage().persistent().set(&AUTHORIZED_CONTRACTS, &empty_authorized);
        
        // Crear tiers predeterminados
        Self::create_default_tiers(&env);
    }
    
    /// Crea los tiers predeterminados
    fn create_default_tiers(env: &Env) {
        let mut metadata: Map<String, NFTMetadata> = Map::new(env);
        
        let bronze_nft = NFTMetadata {
            name: String::from_str(env, "Bronze Rider"),
            tier: String::from_str(env, "Bronze"),
            trips_required: 10,
            image_uri: String::from_str(env, "https://example.com/bronze.png"),
            description: String::from_str(env, "Awarded for completing 10 trips"),
        };
        
        let silver_nft = NFTMetadata {
            name: String::from_str(env, "Silver Traveler"),
            tier: String::from_str(env, "Silver"),
            trips_required: 25,
            image_uri: String::from_str(env, "https://example.com/silver.png"),
            description: String::from_str(env, "Awarded for completing 25 trips"),
        };
        
        let gold_nft = NFTMetadata {
            name: String::from_str(env, "Gold Explorer"),
            tier: String::from_str(env, "Gold"),
            trips_required: 50,
            image_uri: String::from_str(env, "https://example.com/gold.png"),
            description: String::from_str(env, "Awarded for completing 50 trips"),
        };
        
        let platinum_nft = NFTMetadata {
            name: String::from_str(env, "Platinum Legend"),
            tier: String::from_str(env, "Platinum"),
            trips_required: 100,
            image_uri: String::from_str(env, "https://example.com/platinum.png"),
            description: String::from_str(env, "Awarded for completing 100 trips"),
        };
        
        metadata.set(String::from_str(env, "Bronze"), bronze_nft);
        metadata.set(String::from_str(env, "Silver"), silver_nft);
        metadata.set(String::from_str(env, "Gold"), gold_nft);
        metadata.set(String::from_str(env, "Platinum"), platinum_nft);
        
        env.storage().persistent().set(&METADATA, &metadata);
    }
    
    /// Autoriza un contrato para que pueda mintear NFTs
    pub fn authorize_contract(env: Env, admin: Address, contract: Address) {
        admin.require_auth();
        
        let stored_admin: Address = env.storage().instance().get(&ADMIN).unwrap();
        if admin != stored_admin {
            panic_with_error!(&env, NFTError::Unauthorized);
        }
        
        let mut authorized: Vec<Address> = env
            .storage()
            .persistent()
            .get(&AUTHORIZED_CONTRACTS)
            .unwrap_or_else(|| Vec::new(&env));
        
        authorized.push_back(contract);
        env.storage().persistent().set(&AUTHORIZED_CONTRACTS, &authorized);
    }
    
    /// Crea un nuevo tipo de NFT (solo admin)
    pub fn create_nft_tier(
        env: Env,
        admin: Address,
        tier_name: String,
        trips_required: u32,
        image_uri: String,
        description: String
    ) {
        admin.require_auth();
        
        let stored_admin: Address = env.storage().instance().get(&ADMIN).unwrap();
        if admin != stored_admin {
            panic_with_error!(&env, NFTError::Unauthorized);
        }
        
        let mut metadata: Map<String, NFTMetadata> = env
            .storage()
            .persistent()
            .get(&METADATA)
            .unwrap_or_else(|| Map::new(&env));
        
        // Verificar que el tier no exista
        if metadata.contains_key(tier_name.clone()) {
            panic_with_error!(&env, NFTError::TierAlreadyExists);
        }
        
        let nft_metadata = NFTMetadata {
            name: tier_name.clone(),
            tier: tier_name.clone(),
            trips_required,
            image_uri,
            description,
        };
        
        metadata.set(tier_name.clone(), nft_metadata);
        env.storage().persistent().set(&METADATA, &metadata);
        
        env.events().publish(
            (Symbol::new(&env, "tier_created"), tier_name),
            trips_required
        );
    }
    
    /// Mintea un NFT para un usuario (solo contratos autorizados)
    pub fn mint_for_passenger(
        env: Env,
        caller: Address, // AÑADIR: Pasar explícitamente el caller
        passenger: Address,
        tier_name: String
    ) {
        // El caller debe autenticarse
        caller.require_auth();
        
        // Verificar que el caller está autorizado
        let authorized: Vec<Address> = env
            .storage()
            .persistent()
            .get(&AUTHORIZED_CONTRACTS)
            .unwrap_or_else(|| Vec::new(&env));
        
        let mut is_authorized = false;
        for auth_contract in authorized.iter() {
            if auth_contract == caller {
                is_authorized = true;
                break;
            }
        }
        
        if !is_authorized {
            panic_with_error!(&env, NFTError::CallerNotAuthorized);
        }
        
        let metadata: Map<String, NFTMetadata> = env
            .storage()
            .persistent()
            .get(&METADATA)
            .unwrap_or_else(|| Map::new(&env));
    
        let nft_metadata = metadata.get(tier_name.clone())
            .ok_or(NFTError::TierNotFound)
            .unwrap();
    
        // Verificar que el usuario no tenga ya este NFT
        let mut owned_nfts: Map<Address, Vec<NFTMetadata>> = env
            .storage()
            .persistent()
            .get(&OWNED_NFTS)
            .unwrap_or_else(|| Map::new(&env));
    
        let mut user_nfts = owned_nfts.get(passenger.clone()).unwrap_or_else(|| Vec::new(&env));
        
        // Verificar si ya tiene este tier
        for nft in user_nfts.iter() {
            if nft.tier == tier_name {
                return; // Ya tiene este NFT, no hacer nada
            }
        }
        
        user_nfts.push_back(nft_metadata.clone());
        owned_nfts.set(passenger.clone(), user_nfts);
        env.storage().persistent().set(&OWNED_NFTS, &owned_nfts);
    
        env.events().publish(
            (Symbol::new(&env, "nft_minted"), passenger),
            (tier_name, nft_metadata.trips_required)
        );
    }
    
    /// Obtiene metadata de un tier
    pub fn get_tier_metadata(env: Env, tier_name: String) -> Option<NFTMetadata> {
        let metadata: Map<String, NFTMetadata> = env
            .storage()
            .persistent()
            .get(&METADATA)
            .unwrap_or_else(|| Map::new(&env));
        
        metadata.get(tier_name)
    }
    
    /// Obtiene todos los tiers disponibles
    pub fn get_all_tiers(env: Env) -> Vec<(String, NFTMetadata)> {
        let metadata: Map<String, NFTMetadata> = env
            .storage()
            .persistent()
            .get(&METADATA)
            .unwrap_or_else(|| Map::new(&env));
        
        let mut result = Vec::new(&env);
        for (name, meta) in metadata.iter() {
            result.push_back((name, meta));
        }
        result
    }
    
    /// Obtiene los NFTs de un usuario
    pub fn get_user_nfts(env: Env, user: Address) -> Vec<NFTMetadata> {
        let owned_nfts: Map<Address, Vec<NFTMetadata>> = env
            .storage()
            .persistent()
            .get(&OWNED_NFTS)
            .unwrap_or_else(|| Map::new(&env));
        
        owned_nfts.get(user).unwrap_or_else(|| Vec::new(&env))
    }
    
    /// Obtiene el número de NFTs que tiene un usuario
    pub fn get_user_nft_count(env: Env, user: Address) -> u32 {
        let nfts = Self::get_user_nfts(env, user);
        nfts.len()
    }
    
    /// Verifica si un usuario tiene un NFT específico
    pub fn has_nft(env: Env, user: Address, tier_name: String) -> bool {
        let nfts = Self::get_user_nfts(env, user);
        for nft in nfts.iter() {
            if nft.tier == tier_name {
                return true;
            }
        }
        false
    }
}