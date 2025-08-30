#![no_std]
use soroban_sdk::{
    contract, contractimpl, contracttype, Address, Env, Map, Symbol, Vec,
    symbol_short, panic_with_error, token
};

use soroban_sdk::IntoVal;

const NFT_CONTRACT: Symbol = symbol_short!("nft_cont");

// Símbolos para las claves de storage
const DRIVERS: Symbol = symbol_short!("drivers");
const TRIPS: Symbol = symbol_short!("trips");
const ADMIN: Symbol = symbol_short!("admin");
const BALANCES: Symbol = symbol_short!("balances");
const XLM_TOKEN: Symbol = symbol_short!("xlm_token");
const NEXT_DRIVER_ID: Symbol = symbol_short!("next_id");

// Errores del contrato
#[contracttype]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    DriverNotFound = 1,
    DriverAlreadyExists = 2,
    InvalidPayment = 3,
    Unauthorized = 4,
    AlreadyInitialized = 5,
    InsufficientBalance = 6,
    TransferFailed = 7,
    InvalidAmount = 8,
    ContractNotInitialized = 9,
    SelfTransfer = 10,
}

// Implementar From para convertir Error personalizado a soroban_sdk::Error
impl From<Error> for soroban_sdk::Error {
    fn from(error: Error) -> Self {
        soroban_sdk::Error::from_type_and_code(
            soroban_sdk::xdr::ScErrorType::Contract,
            soroban_sdk::xdr::ScErrorCode::try_from(error as i32).unwrap(),
        )
    }
}

// Estructura para información del chofer
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DriverInfo {
    pub wallet: Address,
    pub total_earnings: i128,
    pub total_trips: u32,
    pub is_active: bool,
    pub balance: i128, // Balance pendiente de retiro
}

// Estructura para información de pasajero
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PassengerInfo {
    pub total_trips: u32,
    pub total_spent: i128,
}

// Niveles de NFT según viajes
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NFTTier {
    Bronze,   // 10 viajes
    Silver,   // 25 viajes
    Gold,     // 50 viajes
    Platinum, // 100 viajes
}

#[contract]
pub struct TransportContract;

#[contractimpl]
impl TransportContract {
    
    /// Inicializa el contrato (solo una vez)
    pub fn initialize(env: Env, admin: Address, xlm_token: Address) {
        // Verificar que el admin esté autenticado
        admin.require_auth();
        
        // Verificar que no esté ya inicializado
        if env.storage().instance().has(&ADMIN) {
            panic_with_error!(&env, Error::AlreadyInitialized);
        }
        
        // Guardar admin y token XLM
        env.storage().instance().set(&ADMIN, &admin);
        env.storage().instance().set(&XLM_TOKEN, &xlm_token);
        env.storage().instance().set(&NEXT_DRIVER_ID, &1u32);
        
        // Inicializar mapas vacíos
        let empty_drivers: Map<u32, DriverInfo> = Map::new(&env);
        let empty_trips: Map<Address, PassengerInfo> = Map::new(&env);
        let empty_balances: Map<Address, i128> = Map::new(&env);
        
        env.storage().persistent().set(&DRIVERS, &empty_drivers);
        env.storage().persistent().set(&TRIPS, &empty_trips);
        env.storage().persistent().set(&BALANCES, &empty_balances);
    }


    pub fn set_nft_contract(env: Env, admin: Address, nft_contract: Address) {
        admin.require_auth();
        Self::require_initialized(&env);
        
        let stored_admin: Address = env.storage().instance().get(&ADMIN).unwrap();
        if admin != stored_admin {
            panic_with_error!(&env, Error::Unauthorized);
        }
        
        env.storage().instance().set(&NFT_CONTRACT, &nft_contract);
    }
    
    
    /// Registra un nuevo chofer y devuelve su ID único
    pub fn register_driver(env: Env, driver_wallet: Address) -> u32 {
        // El chofer debe autenticarse
        driver_wallet.require_auth();
        
        // Verificar que el contrato esté inicializado
        Self::require_initialized(&env);
        
        let mut drivers: Map<u32, DriverInfo> = env
            .storage()
            .persistent()
            .get(&DRIVERS)
            .unwrap_or_else(|| Map::new(&env));
        
        // Verificar que el chofer no esté ya registrado
        for (_, driver_info) in drivers.iter() {
            if driver_info.wallet == driver_wallet {
                panic_with_error!(&env, Error::DriverAlreadyExists);
            }
        }
        
        // Obtener y incrementar el siguiente ID de chofer
        let driver_id: u32 = env.storage().instance().get(&NEXT_DRIVER_ID).unwrap_or(1);
        env.storage().instance().set(&NEXT_DRIVER_ID, &(driver_id + 1));
        
        // Crear nuevo chofer
        let driver_info = DriverInfo {
            wallet: driver_wallet.clone(),
            total_earnings: 0,
            total_trips: 0,
            is_active: true,
            balance: 0,
        };
        
        drivers.set(driver_id, driver_info);
        env.storage().persistent().set(&DRIVERS, &drivers);
        
        // Emitir evento
        env.events().publish(
            (Symbol::new(&env, "driver_registered"), driver_id),
            driver_wallet
        );
        
        driver_id
    }
    
    /// Deposita XLM en el contrato para pagar viajes
    pub fn deposit_xlm(env: Env, passenger: Address, amount: i128) {
        // El pasajero debe autenticarse
        passenger.require_auth();
        
        Self::require_initialized(&env);
        
        // Verificar que el monto sea positivo
        if amount <= 0 {
            panic_with_error!(&env, Error::InvalidAmount);
        }
        
        let xlm_token: Address = env.storage().instance().get(&XLM_TOKEN).unwrap();
        let contract_address = env.current_contract_address();
        
        // Realizar transferencia real de XLM al contrato
        token::Client::new(&env, &xlm_token).transfer(
            &passenger,
            &contract_address,
            &amount
        );
        
        // Obtener y actualizar balance del pasajero
        let mut balances: Map<Address, i128> = env
            .storage()
            .persistent()
            .get(&BALANCES)
            .unwrap_or_else(|| Map::new(&env));
            
        let current_balance = balances.get(passenger.clone()).unwrap_or(0);
        let new_balance = current_balance.checked_add(amount)
            .ok_or(Error::InvalidAmount)
            .unwrap();
        
        balances.set(passenger.clone(), new_balance);
        env.storage().persistent().set(&BALANCES, &balances);
        
        // Emitir evento de depósito
        env.events().publish(
            (Symbol::new(&env, "xlm_deposited"), passenger.clone()),
            amount
        );
    }
    
    /// Realiza un pago de pasajero a chofer
    pub fn pay_ride(
        env: Env,
        passenger: Address,
        driver_id: u32,
        amount: i128
    ) {
        // El pasajero debe autenticarse
        passenger.require_auth();
        
        Self::require_initialized(&env);
        
        // Verificar que el monto sea positivo
        if amount <= 0 {
            panic_with_error!(&env, Error::InvalidAmount);
        }
        
        // Verificar que el pasajero no se esté pagando a sí mismo (si fuera chofer)
        let drivers: Map<u32, DriverInfo> = env
            .storage()
            .persistent()
            .get(&DRIVERS)
            .unwrap_or_else(|| Map::new(&env));
            
        let driver_info = drivers
            .get(driver_id)
            .ok_or(Error::DriverNotFound)
            .unwrap();
        
        if driver_info.wallet == passenger {
            panic_with_error!(&env, Error::SelfTransfer);
        }
        
        // Verificar que el chofer esté activo
        if !driver_info.is_active {
            panic_with_error!(&env, Error::DriverNotFound);
        }
        
        // Verificar balance del pasajero
        let mut balances: Map<Address, i128> = env
            .storage()
            .persistent()
            .get(&BALANCES)
            .unwrap_or_else(|| Map::new(&env));
            
        let passenger_balance = balances.get(passenger.clone()).unwrap_or(0);
        if passenger_balance < amount {
            panic_with_error!(&env, Error::InsufficientBalance);
        }
        
        // Actualizar balance del pasajero
        let new_passenger_balance = passenger_balance.checked_sub(amount)
            .ok_or(Error::InvalidAmount)
            .unwrap();
        balances.set(passenger.clone(), new_passenger_balance);
        env.storage().persistent().set(&BALANCES, &balances);
        
        // Actualizar estadísticas del chofer
        let mut drivers_updated = drivers;
        let mut driver_info_updated = driver_info;
        driver_info_updated.total_earnings = driver_info_updated.total_earnings
            .checked_add(amount)
            .ok_or(Error::InvalidAmount)
            .unwrap();
        driver_info_updated.total_trips = driver_info_updated.total_trips
            .checked_add(1)
            .ok_or(Error::InvalidAmount)
            .unwrap();
        driver_info_updated.balance = driver_info_updated.balance
            .checked_add(amount)
            .ok_or(Error::InvalidAmount)
            .unwrap();
        drivers_updated.set(driver_id, driver_info_updated.clone());
        env.storage().persistent().set(&DRIVERS, &drivers_updated);
        
        // Actualizar estadísticas del pasajero
        let mut passenger_trips: Map<Address, PassengerInfo> = env
            .storage()
            .persistent()
            .get(&TRIPS)
            .unwrap_or_else(|| Map::new(&env));
            
        let current_passenger_info = passenger_trips.get(passenger.clone()).unwrap_or(PassengerInfo {
            total_trips: 0,
            total_spent: 0,
        });
        
        let new_passenger_info = PassengerInfo {
            total_trips: current_passenger_info.total_trips.checked_add(1)
                .ok_or(Error::InvalidAmount)
                .unwrap(),
            total_spent: current_passenger_info.total_spent.checked_add(amount)
                .ok_or(Error::InvalidAmount)
                .unwrap(),
        };
        
        passenger_trips.set(passenger.clone(), new_passenger_info.clone());
        env.storage().persistent().set(&TRIPS, &passenger_trips);
        
        // Emitir evento de pago
        env.events().publish(
            (Symbol::new(&env, "ride_paid"), passenger.clone()),
            (driver_id, amount, new_passenger_info.total_trips)
        );
        
        // Verificar si el pasajero merece un NFT
        Self::check_and_reward_nft(&env, &passenger, new_passenger_info.total_trips);
    }
    
    // Función corregida en el contrato de transporte
fn check_and_reward_nft(env: &Env, passenger: &Address, trip_count: u32) {
    let tier_name = match trip_count {
        10 => Some("Bronze"),
        25 => Some("Silver"),
        50 => Some("Gold"),
        100 => Some("Platinum"),
        _ => None,
    };
    
    if let Some(tier) = tier_name {
        // Obtener la dirección del contrato NFT
        if let Some(nft_contract_addr) = env.storage().instance().get::<Symbol, Address>(&NFT_CONTRACT) {
            let contract_address = env.current_contract_address(); // Dirección del contrato de transporte
            
            // Llamar al contrato NFT para mintear el NFT
            // CAMBIO: Pasar la dirección del contrato de transporte como caller
            env.invoke_contract::<()>(
                &nft_contract_addr,
                &Symbol::new(env, "mint_for_passenger"),
                (contract_address, passenger.clone(), tier).into_val(env), // Pasar contract_address como caller
            );
            
            // También emitir evento local
            env.events().publish(
                (Symbol::new(env, "nft_reward_earned"), passenger.clone()),
                (tier, trip_count)
            );
        }
    }
}

    // Agregar método para obtener el contrato NFT configurado
pub fn get_nft_contract(env: Env) -> Option<Address> {
    env.storage().instance().get(&NFT_CONTRACT)
}
    
    /// Permite a un chofer retirar sus ganancias
    pub fn withdraw_earnings(env: Env, driver_id: u32) {
        Self::require_initialized(&env);
        
        let mut drivers: Map<u32, DriverInfo> = env
            .storage()
            .persistent()
            .get(&DRIVERS)
            .unwrap_or_else(|| Map::new(&env));
            
        let mut driver_info = drivers
            .get(driver_id)
            .ok_or(Error::DriverNotFound)
            .unwrap();
        
        // El chofer debe autenticarse
        driver_info.wallet.require_auth();
        
        let withdraw_amount = driver_info.balance;
        if withdraw_amount <= 0 {
            panic_with_error!(&env, Error::InsufficientBalance);
        }
        
        let xlm_token: Address = env.storage().instance().get(&XLM_TOKEN).unwrap();
        let contract_address = env.current_contract_address();
        
        // Realizar retiro real de XLM
        token::Client::new(&env, &xlm_token).transfer(
            &contract_address,
            &driver_info.wallet,
            &withdraw_amount
        );
        
        // Actualizar balance del chofer
        driver_info.balance = 0;
        drivers.set(driver_id, driver_info.clone());
        env.storage().persistent().set(&DRIVERS, &drivers);
        
        // Emitir evento de retiro
        env.events().publish(
            (Symbol::new(&env, "earnings_withdrawn"), driver_id),
            withdraw_amount
        );
    }
    
    /// Permite al admin desactivar/activar un chofer
    pub fn toggle_driver_status(env: Env, admin: Address, driver_id: u32) {
        admin.require_auth();
        Self::require_initialized(&env);
        
        // Verificar que es el admin
        let stored_admin: Address = env.storage().instance().get(&ADMIN).unwrap();
        if admin != stored_admin {
            panic_with_error!(&env, Error::Unauthorized);
        }
        
        let mut drivers: Map<u32, DriverInfo> = env
            .storage()
            .persistent()
            .get(&DRIVERS)
            .unwrap_or_else(|| Map::new(&env));
            
        let mut driver_info = drivers
            .get(driver_id)
            .ok_or(Error::DriverNotFound)
            .unwrap();
            
        driver_info.is_active = !driver_info.is_active;
        drivers.set(driver_id, driver_info.clone());
        env.storage().persistent().set(&DRIVERS, &drivers);
        
        // Emitir evento
        env.events().publish(
            (Symbol::new(&env, "driver_status_changed"), driver_id),
            driver_info.is_active
        );
    }
    
    /// Verifica que el contrato esté inicializado
    fn require_initialized(env: &Env) {
        if !env.storage().instance().has(&ADMIN) {
            panic_with_error!(env, Error::ContractNotInitialized);
        }
    }
    
    /// Obtiene información de un chofer
    pub fn get_driver_info(env: Env, driver_id: u32) -> Option<DriverInfo> {
        let drivers: Map<u32, DriverInfo> = env
            .storage()
            .persistent()
            .get(&DRIVERS)
            .unwrap_or_else(|| Map::new(&env));
            
        drivers.get(driver_id)
    }
    
    /// Obtiene información completa de un pasajero
    pub fn get_passenger_info(env: Env, passenger: Address) -> PassengerInfo {
        let trips: Map<Address, PassengerInfo> = env
            .storage()
            .persistent()
            .get(&TRIPS)
            .unwrap_or_else(|| Map::new(&env));
            
        trips.get(passenger).unwrap_or(PassengerInfo {
            total_trips: 0,
            total_spent: 0,
        })
    }
    
    /// Obtiene el número total de viajes de un pasajero
    pub fn get_passenger_trips(env: Env, passenger: Address) -> u32 {
        Self::get_passenger_info(env, passenger).total_trips
    }
    
    /// Obtiene el balance de XLM de un usuario en el contrato
    pub fn get_balance(env: Env, address: Address) -> i128 {
        let balances: Map<Address, i128> = env
            .storage()
            .persistent()
            .get(&BALANCES)
            .unwrap_or_else(|| Map::new(&env));
            
        balances.get(address).unwrap_or(0)
    }
    
    /// Obtiene todos los choferes activos
    pub fn get_active_drivers(env: Env) -> Vec<(u32, DriverInfo)> {
        let drivers: Map<u32, DriverInfo> = env
            .storage()
            .persistent()
            .get(&DRIVERS)
            .unwrap_or_else(|| Map::new(&env));
            
        let mut result = Vec::new(&env);
        for (id, info) in drivers.iter() {
            if info.is_active {
                result.push_back((id, info));
            }
        }
        result
    }
    
    /// Obtiene todos los choferes (activos e inactivos) - solo para admin
    pub fn get_all_drivers(env: Env, admin: Address) -> Vec<(u32, DriverInfo)> {
        admin.require_auth();
        Self::require_initialized(&env);
        
        let stored_admin: Address = env.storage().instance().get(&ADMIN).unwrap();
        if admin != stored_admin {
            panic_with_error!(&env, Error::Unauthorized);
        }
        
        let drivers: Map<u32, DriverInfo> = env
            .storage()
            .persistent()
            .get(&DRIVERS)
            .unwrap_or_else(|| Map::new(&env));
            
        let mut result = Vec::new(&env);
        for (id, info) in drivers.iter() {
            result.push_back((id, info));
        }
        result
    }
    
    /// Obtiene estadísticas generales del contrato
    pub fn get_contract_stats(env: Env) -> (u32, u32, i128) {
        let drivers: Map<u32, DriverInfo> = env
            .storage()
            .persistent()
            .get(&DRIVERS)
            .unwrap_or_else(|| Map::new(&env));
            
        let trips: Map<Address, PassengerInfo> = env
            .storage()
            .persistent()
            .get(&TRIPS)
            .unwrap_or_else(|| Map::new(&env));
            
        let total_drivers = drivers.len();
        let total_passengers = trips.len();
        
        let mut total_earnings = 0i128;
        for (_, info) in drivers.iter() {
            total_earnings = total_earnings.checked_add(info.total_earnings)
                .unwrap_or(total_earnings);
        }
        
        (total_drivers, total_passengers, total_earnings)
    }
    
    /// Función para verificar si el contrato está inicializado
    pub fn is_initialized(env: Env) -> bool {
        env.storage().instance().has(&ADMIN)
    }
    
    /// Obtiene la dirección del admin
    pub fn get_admin(env: Env) -> Option<Address> {
        env.storage().instance().get(&ADMIN)
    }
    
    /// Obtiene el token XLM configurado
    pub fn get_xlm_token(env: Env) -> Option<Address> {
        env.storage().instance().get(&XLM_TOKEN)
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use soroban_sdk::{testutils::Address as _, Env};

    fn create_xlm_token(e: &Env) -> Address {
        let admin = Address::generate(e);
        e.register_stellar_asset_contract(admin)
    }

    #[test]
    fn test_initialize_contract() {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register_contract(None, TransportContract);
        let client = TransportContractClient::new(&env, &contract_id);
        
        let admin = Address::generate(&env);
        let xlm_token = create_xlm_token(&env);
        
        client.initialize(&admin, &xlm_token);
        
        assert_eq!(client.get_admin().unwrap(), admin);
        assert_eq!(client.get_xlm_token().unwrap(), xlm_token);
        assert!(client.is_initialized());
    }

    #[test]
    fn test_register_driver() {
        let env = Env::default();
        env.mock_all_auths();
        
        let contract_id = env.register_contract(None, TransportContract);
        let client = TransportContractClient::new(&env, &contract_id);
        
        let admin = Address::generate(&env);
        let driver = Address::generate(&env);
        let xlm_token = create_xlm_token(&env);
        
        // Inicializar contrato
        client.initialize(&admin, &xlm_token);
        
        // Registrar chofer
        let driver_id = client.register_driver(&driver);
        assert_eq!(driver_id, 1);
        
        // Verificar chofer
        let driver_info = client.get_driver_info(&driver_id).unwrap();
        assert_eq!(driver_info.wallet, driver);
        assert_eq!(driver_info.total_earnings, 0);
        assert_eq!(driver_info.total_trips, 0);
        assert_eq!(driver_info.balance, 0);
    }

    #[test]
    #[should_panic(expected = "HostError: Error(Contract, #2)")]
    fn test_register_same_driver_twice() {
        let env = Env::default();
        env.mock_all_auths();
        
        let contract_id = env.register_contract(None, TransportContract);
        let client = TransportContractClient::new(&env, &contract_id);
        
        let admin = Address::generate(&env);
        let driver = Address::generate(&env);
        let xlm_token = create_xlm_token(&env);
        
        client.initialize(&admin, &xlm_token);
        client.register_driver(&driver);
        client.register_driver(&driver); // Esto debería fallar
    }
}