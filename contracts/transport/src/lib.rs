#![no_std]
use soroban_sdk::{
    contract, contractimpl, contracttype, Address, Env, Map, Symbol, Vec,
    symbol_short, panic_with_error
};

// Símbolos para las claves de storage
const DRIVERS: Symbol = symbol_short!("drivers");
const TRIPS: Symbol = symbol_short!("trips");
const ADMIN: Symbol = symbol_short!("admin");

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
}

// Niveles de NFT según viajes
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NFTTier {
    Bronze,   // 10 viajes (para testing fácil)
    Silver,   // 25 viajes
    Gold,     // 50 viajes
    Platinum, // 100 viajes
}

#[contract]
pub struct TransportContract;

#[contractimpl]
impl TransportContract {
    
    /// Inicializa el contrato (solo una vez)
    pub fn initialize(env: Env, admin: Address) {
        // Verificar que el admin esté autenticado
        admin.require_auth();
        
        // Verificar que no esté ya inicializado
        if env.storage().instance().has(&ADMIN) {
            panic_with_error!(&env, Error::AlreadyInitialized);
        }
        
        // Guardar admin
        env.storage().instance().set(&ADMIN, &admin);
        
        // Inicializar mapas vacíos
        let empty_drivers: Map<u32, DriverInfo> = Map::new(&env);
        let empty_trips: Map<Address, u32> = Map::new(&env);
        
        env.storage().persistent().set(&DRIVERS, &empty_drivers);
        env.storage().persistent().set(&TRIPS, &empty_trips);
    }
    
    /// Registra un nuevo chofer
    pub fn register_driver(env: Env, driver_id: u32, driver_wallet: Address) {
        // El chofer debe autenticarse
        driver_wallet.require_auth();
        
        let mut drivers: Map<u32, DriverInfo> = env
            .storage()
            .persistent()
            .get(&DRIVERS)
            .unwrap_or_else(|| Map::new(&env));
            
        // Verificar que el chofer no existe
        if drivers.contains_key(driver_id) {
            panic_with_error!(&env, Error::DriverAlreadyExists);
        }
        
        // Crear nuevo chofer
        let driver_info = DriverInfo {
            wallet: driver_wallet.clone(),
            total_earnings: 0,
            total_trips: 0,
            is_active: true,
        };
        
        drivers.set(driver_id, driver_info);
        env.storage().persistent().set(&DRIVERS, &drivers);
        
        // Emitir evento
        env.events().publish(
            (Symbol::new(&env, "driver_registered"), driver_id),
            driver_wallet
        );
    }
    
    /// Realiza un pago de pasajero a chofer usando XLM nativo
    pub fn pay_ride(
        env: Env,
        passenger: Address,
        driver_id: u32,
        amount: i128
    ) {
        // El pasajero debe autenticarse
        passenger.require_auth();
        
        // Verificar que el monto sea positivo (mínimo 1 stroop = 0.0000001 XLM)
        if amount <= 0 {
            panic_with_error!(&env, Error::InvalidPayment);
        }
        
        // Obtener información del chofer
        let mut drivers: Map<u32, DriverInfo> = env
            .storage()
            .persistent()
            .get(&DRIVERS)
            .unwrap_or_else(|| Map::new(&env));
            
        let mut driver_info = drivers
            .get(driver_id)
            .ok_or(Error::DriverNotFound)
            .unwrap();
        
        // Verificar que el chofer esté activo
        if !driver_info.is_active {
            panic_with_error!(&env, Error::DriverNotFound);
        }
        
        // Para XLM nativo, en un contrato real esto se manejaría a través de operaciones de Stellar
        // Por ahora, simulamos la transferencia actualizando las estadísticas
        
        // Actualizar estadísticas del chofer
        driver_info.total_earnings += amount;
        driver_info.total_trips += 1;
        drivers.set(driver_id, driver_info.clone());
        
        // Actualizar contador de viajes del pasajero
        let mut passenger_trips: Map<Address, u32> = env
            .storage()
            .persistent()
            .get(&TRIPS)
            .unwrap_or_else(|| Map::new(&env));
            
        let current_trips = passenger_trips.get(passenger.clone()).unwrap_or(0);
        let new_trip_count = current_trips + 1;
        passenger_trips.set(passenger.clone(), new_trip_count);
        
        // Guardar cambios
        env.storage().persistent().set(&DRIVERS, &drivers);
        env.storage().persistent().set(&TRIPS, &passenger_trips);
        
        // Emitir evento de pago
        env.events().publish(
            (Symbol::new(&env, "ride_paid"), passenger.clone()),
            (driver_id, amount, new_trip_count)
        );
        
        // Verificar si el pasajero merece un NFT
        Self::check_and_reward_nft(env, passenger, new_trip_count);
    }
    
    /// Verifica si el pasajero merece un NFT y emite evento
    fn check_and_reward_nft(env: Env, passenger: Address, trip_count: u32) {
        let nft_tier = match trip_count {
            10 => Some(NFTTier::Bronze),   // Reducido para testing
            25 => Some(NFTTier::Silver),
            50 => Some(NFTTier::Gold),
            100 => Some(NFTTier::Platinum),
            _ => None,
        };
        
        if let Some(tier) = nft_tier {
            // Emitir evento para recompensa NFT
            env.events().publish(
                (Symbol::new(&env, "nft_reward_earned"), passenger.clone()),
                (tier, trip_count)
            );
        }
    }
    
    /// Permite al admin desactivar/activar un chofer
    pub fn toggle_driver_status(env: Env, admin: Address, driver_id: u32) {
        admin.require_auth();
        
        // Verificar que es el admin
        let stored_admin: Address = env
            .storage()
            .instance()
            .get(&ADMIN)
            .unwrap();
        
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
    
    /// Obtiene información de un chofer
    pub fn get_driver_info(env: Env, driver_id: u32) -> Option<DriverInfo> {
        let drivers: Map<u32, DriverInfo> = env
            .storage()
            .persistent()
            .get(&DRIVERS)
            .unwrap_or_else(|| Map::new(&env));
            
        drivers.get(driver_id)
    }
    
    /// Obtiene el número total de viajes de un pasajero
    pub fn get_passenger_trips(env: Env, passenger: Address) -> u32 {
        let trips: Map<Address, u32> = env
            .storage()
            .persistent()
            .get(&TRIPS)
            .unwrap_or_else(|| Map::new(&env));
            
        trips.get(passenger).unwrap_or(0)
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
    
    /// Obtiene todos los choferes (activos e inactivos)
    pub fn get_all_drivers(env: Env) -> Vec<(u32, DriverInfo)> {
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
    
    /// Obtiene las ganancias totales de un chofer
    pub fn get_driver_earnings(env: Env, driver_id: u32) -> i128 {
        if let Some(driver_info) = Self::get_driver_info(env, driver_id) {
            driver_info.total_earnings
        } else {
            0
        }
    }
    
    /// Obtiene el número total de viajes completados por un chofer
    pub fn get_driver_trip_count(env: Env, driver_id: u32) -> u32 {
        if let Some(driver_info) = Self::get_driver_info(env, driver_id) {
            driver_info.total_trips
        } else {
            0
        }
    }
    
    /// Función para obtener estadísticas generales del contrato
    pub fn get_contract_stats(env: Env) -> (u32, u32, i128) {
        let drivers: Map<u32, DriverInfo> = env
            .storage()
            .persistent()
            .get(&DRIVERS)
            .unwrap_or_else(|| Map::new(&env));
            
        let trips: Map<Address, u32> = env
            .storage()
            .persistent()
            .get(&TRIPS)
            .unwrap_or_else(|| Map::new(&env));
            
        let total_drivers = drivers.len();
        let total_passengers = trips.len();
        
        let mut total_earnings = 0i128;
        for (_, info) in drivers.iter() {
            total_earnings += info.total_earnings;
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
}

#[cfg(test)]
mod test {
    use super::*;
    use soroban_sdk::{testutils::Address as _, Env};

    #[test]
    fn test_initialize_contract() {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register_contract(None, TransportContract);
        let client = TransportContractClient::new(&env, &contract_id);
        
        let admin = Address::generate(&env);
        client.initialize(&admin);
        
        assert_eq!(client.get_admin().unwrap(), admin);
        assert!(client.is_initialized());
    }

    #[test]
    fn test_register_and_pay_ride() {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register_contract(None, TransportContract);
        let client = TransportContractClient::new(&env, &contract_id);
        
        let admin = Address::generate(&env);
        let driver = Address::generate(&env);
        let passenger = Address::generate(&env);
        
        // Inicializar contrato
        client.initialize(&admin);
        
        // Registrar chofer
        client.register_driver(&1, &driver);
        
        // Pagar viaje
        let amount = 1_000_000i128; // 0.1 XLM en stroops
        client.pay_ride(&passenger, &1, &amount);
        
        // Verificar estadísticas
        let driver_info = client.get_driver_info(&1).unwrap();
        assert_eq!(driver_info.total_earnings, amount);
        assert_eq!(driver_info.total_trips, 1);
        
        let passenger_trips = client.get_passenger_trips(&passenger);
        assert_eq!(passenger_trips, 1);
    }
}