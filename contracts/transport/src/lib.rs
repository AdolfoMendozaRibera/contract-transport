#![no_std]
use soroban_sdk::{
    contract, contractimpl, contracttype, token, Address, BytesN, Env, Map, String, Symbol
};

// Tipos de datos del contrato
#[contracttype]
pub enum DataKey {
    // Mapeo: chofer_id -> wallet_address
    ChoferWallet(String),
    // Mapeo: pasajero_wallet -> contador de viajes
    PasajeroViajes(Address),
    // Token utilizado para pagos
    PaymentToken,
    // Configuración de recompensas
    RewardConfig,
    // NFT Contract Address para mintear recompensas
    NftContract,
    // Admin del contrato
    Admin,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RewardConfig {
    pub viajes_required: u32,
    pub active: bool,
}

#[contract]
pub struct TransportContract;

#[contractimpl]
impl TransportContract {
    
    /// Inicializa el contrato
    pub fn initialize(
        env: Env,
        admin: Address,
        payment_token: Address,
        nft_contract: Address,
        viajes_for_reward: u32
    ) {
        // Verificar que el admin esté autenticado
        admin.require_auth();
        
        // Configurar datos iniciales
        env.storage().instance().set(&DataKey::Admin, &admin);
        env.storage().instance().set(&DataKey::PaymentToken, &payment_token);
        env.storage().instance().set(&DataKey::NftContract, &nft_contract);
        
        let reward_config = RewardConfig {
            viajes_required: viajes_for_reward,
            active: true,
        };
        env.storage().instance().set(&DataKey::RewardConfig, &reward_config);
    }
    
    /// Registra un chofer con su wallet
    pub fn registrar_chofer(env: Env, chofer_id: String, wallet_chofer: Address) {
        // El chofer debe autenticar su wallet
        wallet_chofer.require_auth();
        
        // Guardar el mapeo chofer_id -> wallet
        let key = DataKey::ChoferWallet(chofer_id.clone());
        env.storage().persistent().set(&key, &wallet_chofer);
        
        // Emitir evento
        env.events().publish(
            (Symbol::new(&env, "chofer_registrado"), chofer_id),
            wallet_chofer
        );
    }
    
    /// Obtener la wallet de un chofer
    pub fn get_chofer_wallet(env: Env, chofer_id: String) -> Option<Address> {
        let key = DataKey::ChoferWallet(chofer_id);
        env.storage().persistent().get(&key)
    }
    
    /// Procesar pago de pasajero a chofer
    pub fn pagar_viaje(
        env: Env,
        pasajero: Address,
        chofer_id: String,
        monto: i128
    ) {
        // El pasajero debe autenticar la transacción
        pasajero.require_auth();
        
        // Obtener wallet del chofer
        let wallet_chofer = Self::get_chofer_wallet(env.clone(), chofer_id.clone())
            .expect("Chofer no registrado");
        
        // Obtener el token de pago
        let payment_token: Address = env.storage()
            .instance()
            .get(&DataKey::PaymentToken)
            .expect("Token de pago no configurado");
        
        // Realizar transferencia del pasajero al chofer
        let token_client = token::Client::new(&env, &payment_token);
        token_client.transfer(&pasajero, &wallet_chofer, &monto);
        
        // Incrementar contador de viajes del pasajero
        let viajes_key = DataKey::PasajeroViajes(pasajero.clone());
        let viajes_actuales: u32 = env.storage()
            .persistent()
            .get(&viajes_key)
            .unwrap_or(0);
        
        let nuevos_viajes = viajes_actuales + 1;
        env.storage().persistent().set(&viajes_key, &nuevos_viajes);
        
        // Verificar si merece recompensa NFT
        Self::check_and_mint_reward(env.clone(), pasajero.clone(), nuevos_viajes);
        
        // Emitir evento de pago
        env.events().publish(
            (Symbol::new(&env, "viaje_pagado"), pasajero.clone()),
            (chofer_id, monto, nuevos_viajes)
        );
    }
    
    /// Verificar y mintear recompensa si corresponde
    fn check_and_mint_reward(env: Env, pasajero: Address, total_viajes: u32) {
        let reward_config: RewardConfig = env.storage()
            .instance()
            .get(&DataKey::RewardConfig)
            .expect("Configuración de recompensas no encontrada");
        
        if !reward_config.active {
            return;
        }
        
        // Verificar si alcanzó el número de viajes requerido
        if total_viajes % reward_config.viajes_required == 0 {
            Self::mint_reward_nft(env, pasajero, total_viajes);
        }
    }
    
    /// Mintear NFT de recompensa
    fn mint_reward_nft(env: Env, pasajero: Address, viajes_milestone: u32) {
        // Log de recompensa otorgada
        /* 
        let nft_contract: Address = env.storage()
            .instance()
            .get(&DataKey::NftContract)
            .expect("Contrato NFT no configurado");
        
        // Crear metadata del NFT
        let nft_id = BytesN::from_array(&env, &[
            viajes_milestone.to_be_bytes()[0],
            viajes_milestone.to_be_bytes()[1], 
            viajes_milestone.to_be_bytes()[2],
            viajes_milestone.to_be_bytes()[3],
            // Agregar algunos bytes del pasajero para unicidad
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0
        ]);
        
        // Llamar al contrato NFT para mintear
        // Nota: Esto requiere que tengas un contrato NFT compatible
        env.invoke_contract::<()>(
            &nft_contract,
            &Symbol::new(&env, "mint"),
            (pasajero.clone(), nft_id).into()
        );
        
        // Emitir evento de recompensa
        env.events().publish(
            (Symbol::new(&env, "recompensa_otorgada"), pasajero),
            viajes_milestone
        );

        */
    }
    
    /// Obtener número total de viajes de un pasajero
    pub fn get_viajes_pasajero(env: Env, pasajero: Address) -> u32 {
        let key = DataKey::PasajeroViajes(pasajero);
        env.storage().persistent().get(&key).unwrap_or(0)
    }
    
    /// Obtener configuración de recompensas
    pub fn get_reward_config(env: Env) -> RewardConfig {
        env.storage()
            .instance()
            .get(&DataKey::RewardConfig)
            .expect("Configuración no encontrada")
    }
    
    /// Actualizar configuración de recompensas (solo admin)
    pub fn update_reward_config(
        env: Env,
        new_viajes_required: u32,
        active: bool
    ) {
        let admin: Address = env.storage()
            .instance()
            .get(&DataKey::Admin)
            .expect("Admin no configurado");
        
        admin.require_auth();
        
        let new_config = RewardConfig {
            viajes_required: new_viajes_required,
            active,
        };
        
        env.storage().instance().set(&DataKey::RewardConfig, &new_config);
        
        env.events().publish(
            (Symbol::new(&env, "config_actualizada"), admin),
            (new_viajes_required, active)
        );
    }
    
    /// Función de utilidad para obtener todos los choferes registrados
    pub fn get_admin(env: Env) -> Address {
        env.storage()
            .instance()
            .get(&DataKey::Admin)
            .expect("Admin no configurado")
    }
}